//! Original, serial Rust decoder for the existing numeric-layout/BF16 model format.
//!
//! This implements RMS normalization, split-half rotary positions, grouped causal
//! attention and SwiGLU from their mathematical definitions. It does not contain
//! generated C, SIMD intrinsics, a process-global model or a thread pool. Quantized
//! blocks retain the format's normalized Hadamard transform and 24-bit block rounding.
use anyhow::{bail, ensure, Context, Result};
use std::collections::BTreeMap;

const CONTEXT: usize = 8192;

#[derive(Clone)]
struct Layer {
    offsets: [usize; 14],
}

#[derive(Clone, Copy)]
struct Quant {
    bits: usize,
    blocks: usize,
}

pub(crate) struct Decoder {
    bytes: Vec<u8>,
    hidden: usize,
    heads: usize,
    kv_heads: usize,
    head_width: usize,
    feed: usize,
    pub(crate) vocab: usize,
    theta: f64,
    epsilon: f64,
    embedding: usize,
    norm: usize,
    output: usize,
    layers: Vec<Layer>,
    quant: BTreeMap<usize, Quant>,
}

/// A request owns its cache; model weights can be shared across concurrent callers.
pub(crate) struct State {
    keys: Vec<Vec<Vec<f64>>>,
    values: Vec<Vec<Vec<f64>>>,
    position: usize,
}

impl Decoder {
    pub(crate) fn load(layout: &str, bytes: Vec<u8>) -> Result<Self> {
        let mut fields = layout.split_ascii_whitespace();
        let mut number = || -> Result<usize> {
            fields
                .next()
                .context("truncated model layout")?
                .parse()
                .context("invalid layout integer")
        };
        let hidden = number()?;
        let count = number()?;
        let heads = number()?;
        let kv_heads = number()?;
        let head_width = number()?;
        let feed = number()?;
        let vocab = number()?;
        let theta: f64 = fields.next().context("missing rotary base")?.parse()?;
        let epsilon: f64 = fields
            .next()
            .context("missing normalization epsilon")?
            .parse()?;
        ensure!(
            hidden > 0 && heads > 0 && kv_heads > 0 && feed > 0 && vocab > 0,
            "zero model dimension"
        );
        ensure!(
            head_width > 0 && head_width % 2 == 0,
            "rotary head width must be positive and even"
        );
        ensure!(
            heads.checked_mul(head_width) == Some(hidden) && heads % kv_heads == 0,
            "inconsistent attention geometry"
        );
        ensure!(
            theta.is_finite() && theta > 0.0 && epsilon.is_finite() && epsilon > 0.0,
            "invalid model constants"
        );
        // Every layer must have fourteen entries; bound allocation by the input itself.
        ensure!(
            count <= layout.len() / 14,
            "layer count exceeds layout input"
        );
        let mut read = || -> Result<usize> {
            fields
                .next()
                .context("truncated tensor layout")?
                .parse()
                .context("invalid tensor offset")
        };
        let embedding = read()?;
        let norm = read()?;
        let output = read()?;
        let mut layers = Vec::with_capacity(count);
        for _ in 0..count {
            let mut offsets = [0; 14];
            for offset in &mut offsets {
                *offset = read()?;
            }
            layers.push(Layer { offsets });
        }
        ensure!(
            fields.next() == Some("NQ"),
            "missing quantization directory"
        );
        let quant_count: usize = fields
            .next()
            .context("missing quantization count")?
            .parse()?;
        ensure!(
            quant_count <= layout.len() / 3,
            "quantization count exceeds layout input"
        );
        let mut quant = BTreeMap::new();
        for _ in 0..quant_count {
            let offset: usize = fields.next().context("missing quantized offset")?.parse()?;
            let bits = fields
                .next()
                .context("missing quantized bit width")?
                .parse()?;
            let blocks = fields
                .next()
                .context("missing quantized block count")?
                .parse()?;
            ensure!(
                (1..=8).contains(&bits) || bits == 16,
                "unsupported quantized bit width"
            );
            ensure!(
                quant.insert(offset, Quant { bits, blocks }).is_none(),
                "duplicate quantized tensor"
            );
        }
        ensure!(fields.next().is_none(), "unexpected layout fields");
        let model = Self {
            bytes,
            hidden,
            heads,
            kv_heads,
            head_width,
            feed,
            vocab,
            theta,
            epsilon,
            embedding,
            norm,
            output,
            layers,
            quant,
        };
        model.validate()?;
        Ok(model)
    }

    fn extent(&self, offset: usize, length: usize) -> Result<()> {
        ensure!(
            offset
                .checked_add(length)
                .is_some_and(|end| end <= self.bytes.len()),
            "tensor exceeds model blob"
        );
        Ok(())
    }

    fn matrix(&self, offset: usize, rows: usize, cols: usize) -> Result<()> {
        let elements = rows.checked_mul(cols).context("tensor shape overflow")?;
        if let Some(q) = self.quant.get(&offset).filter(|q| q.bits < 16) {
            ensure!(
                q.blocks > 0 && elements % q.blocks == 0,
                "invalid quantized block count"
            );
            let width = elements / q.blocks;
            ensure!(
                width.is_power_of_two() && width <= 64 && cols % width == 0,
                "invalid quantized block geometry"
            );
            ensure!(
                width.checked_mul(q.bits).is_some_and(|bits| bits % 8 == 0),
                "unaligned packed block"
            );
            let stride = (width * q.bits / 8)
                .checked_mul(16)
                .and_then(|n| n.checked_add(32))
                .context("superblock extent overflow")?;
            self.extent(
                offset,
                q.blocks
                    .div_ceil(16)
                    .checked_mul(stride)
                    .context("quantized extent overflow")?,
            )
        } else {
            ensure!(offset % 2 == 0, "unaligned BF16 tensor");
            self.extent(
                offset,
                elements.checked_mul(2).context("BF16 extent overflow")?,
            )
        }
    }

    fn validate(&self) -> Result<()> {
        self.matrix(self.embedding, self.vocab, self.hidden)?;
        self.matrix(self.output, self.vocab, self.hidden)?;
        let hidden_bytes = self
            .hidden
            .checked_mul(2)
            .context("normalization extent overflow")?;
        self.extent(self.norm, hidden_bytes)?;
        let kv = self
            .kv_heads
            .checked_mul(self.head_width)
            .context("KV dimension overflow")?;
        for layer in &self.layers {
            let o = layer.offsets;
            for offset in [o[0], o[1]] {
                self.extent(offset, hidden_bytes)?;
            }
            for (offset, rows, cols) in [
                (o[2], self.hidden, self.hidden),
                (o[4], kv, self.hidden),
                (o[6], kv, self.hidden),
                (o[8], self.hidden, self.hidden),
                (o[9], self.feed, self.hidden),
                (o[10], self.feed, self.hidden),
                (o[11], self.hidden, self.feed),
            ] {
                self.matrix(offset, rows, cols)?;
            }
            for (offset, length) in [
                (o[3], self.hidden),
                (o[5], kv),
                (o[7], kv),
                (o[12], self.head_width),
                (o[13], self.head_width),
            ] {
                if offset != 0 {
                    self.extent(
                        offset,
                        length.checked_mul(2).context("vector extent overflow")?,
                    )?;
                }
            }
        }
        Ok(())
    }

    fn bf16(&self, offset: usize, index: usize) -> f64 {
        let at = offset + index * 2;
        let bits = u16::from_le_bytes([self.bytes[at], self.bytes[at + 1]]);
        f64::from(f32::from_bits(u32::from(bits) << 16))
    }

    fn float(&self, at: usize) -> f64 {
        f64::from(f32::from_le_bytes([
            self.bytes[at],
            self.bytes[at + 1],
            self.bytes[at + 2],
            self.bytes[at + 3],
        ]))
    }

    fn packed(&self, at: usize, index: usize, bits: usize) -> usize {
        let first = index * bits;
        (0..bits).fold(0, |code, shift| {
            code | (usize::from(
                (self.bytes[at + (first + shift) / 8] >> ((first + shift) % 8)) & 1,
            ) << shift)
        })
    }

    fn block(
        &self,
        offset: usize,
        elements: usize,
        block: usize,
        q: Quant,
    ) -> (Vec<f64>, f64, f64) {
        let width = elements / q.blocks;
        let packed_bytes = width * q.bits / 8;
        let base = offset + (block / 16) * (32 + 16 * packed_bytes);
        let local = block % 16;
        let scale = self.float(base) * self.packed(base + 8, local, 6) as f64 / 63.0;
        let minimum = -self.float(base + 4) * self.packed(base + 20, local, 6) as f64 / 63.0;
        let start = base + 32 + local * packed_bytes;
        (
            (0..width)
                .map(|j| self.packed(start, j, q.bits) as f64)
                .collect(),
            scale,
            minimum,
        )
    }

    fn row(&self, offset: usize, rows: usize, cols: usize, row: usize) -> Vec<f64> {
        if let Some(q) = self.quant.get(&offset).copied().filter(|q| q.bits < 16) {
            let width = rows * cols / q.blocks;
            let mut result = Vec::with_capacity(cols);
            for b in row * cols / width..(row + 1) * cols / width {
                let (codes, scale, minimum) = self.block(offset, rows * cols, b, q);
                let mut values: Vec<_> = codes.iter().map(|c| scale * c + minimum).collect();
                hadamard(&mut values);
                result.extend(values);
            }
            result
        } else {
            (0..cols)
                .map(|j| self.bf16(offset, row * cols + j))
                .collect()
        }
    }

    fn project(&self, offset: usize, rows: usize, x: &[f64]) -> Vec<f64> {
        if let Some(q) = self.quant.get(&offset).copied().filter(|q| q.bits < 16) {
            let width = rows * x.len() / q.blocks;
            let transformed: Vec<Vec<f64>> = x
                .chunks_exact(width)
                .map(|input| {
                    let mut values = input.to_vec();
                    hadamard(&mut values);
                    values
                })
                .collect();
            (0..rows)
                .map(|r| {
                    let mut fixed_sum = 0.0;
                    for (j, activation) in transformed.iter().enumerate() {
                        let (codes, scale, minimum) =
                            self.block(offset, rows * x.len(), r * transformed.len() + j, q);
                        let sum: f64 = activation.iter().sum();
                        let dot = if q.bits == 4 {
                            let peak = activation.iter().map(|x| x.abs()).fold(0.0, f64::max);
                            let step = peak / 127.0;
                            if step == 0.0 {
                                0.0
                            } else {
                                codes
                                    .iter()
                                    .zip(activation)
                                    .map(|(code, value)| {
                                        code * (value / step).round_ties_even().clamp(-127.0, 127.0)
                                    })
                                    .sum::<f64>()
                                    * step
                            }
                        } else {
                            codes
                                .iter()
                                .zip(activation)
                                .map(|(code, value)| code * value)
                                .sum()
                        };
                        fixed_sum +=
                            ((scale * dot + minimum * sum) * 16_777_216.0).round_ties_even();
                    }
                    fixed_sum / 16_777_216.0
                })
                .collect()
        } else {
            (0..rows)
                .map(|r| {
                    x.iter()
                        .enumerate()
                        .map(|(j, value)| self.bf16(offset, r * x.len() + j) * value)
                        .sum()
                })
                .collect()
        }
    }

    fn normalize(&self, input: &[f64], weights: usize) -> Vec<f64> {
        let rms =
            (input.iter().map(|v| v * v).sum::<f64>() / input.len() as f64 + self.epsilon).sqrt();
        input
            .iter()
            .enumerate()
            .map(|(j, v)| v / rms * self.bf16(weights, j))
            .collect()
    }

    fn rotate(&self, values: &mut [f64], position: usize) {
        let half = self.head_width / 2;
        for head in values.chunks_exact_mut(self.head_width) {
            for j in 0..half {
                let phase =
                    position as f64 * self.theta.powf(-2.0 * j as f64 / self.head_width as f64);
                let (sin, cos) = phase.sin_cos();
                let (left, right) = (head[j], head[j + half]);
                head[j] = left * cos - right * sin;
                head[j + half] = left * sin + right * cos;
            }
        }
    }

    pub(crate) fn state(&self) -> State {
        State {
            keys: vec![Vec::new(); self.layers.len()],
            values: vec![Vec::new(); self.layers.len()],
            position: 0,
        }
    }

    pub(crate) fn step(&self, token: usize, state: &mut State) -> Result<Vec<f64>> {
        ensure!(
            token < self.vocab && state.position < CONTEXT,
            "token or context outside model range"
        );
        ensure!(
            state.keys.len() == self.layers.len() && state.values.len() == self.layers.len(),
            "cache does not match model"
        );
        let mut residual = self.row(self.embedding, self.vocab, self.hidden, token);
        for (index, layer) in self.layers.iter().enumerate() {
            let o = layer.offsets;
            let normalized = self.normalize(&residual, o[0]);
            let mut qkv: Vec<Vec<f64>> = [self.heads, self.kv_heads, self.kv_heads]
                .iter()
                .enumerate()
                .map(|(kind, heads)| {
                    let mut projection =
                        self.project(o[2 + kind * 2], heads * self.head_width, &normalized);
                    if o[3 + kind * 2] != 0 {
                        for (j, value) in projection.iter_mut().enumerate() {
                            *value += self.bf16(o[3 + kind * 2], j);
                        }
                    }
                    projection
                })
                .collect();
            for kind in 0..2 {
                if o[12 + kind] != 0 {
                    for head in qkv[kind].chunks_exact_mut(self.head_width) {
                        head.copy_from_slice(&self.normalize(head, o[12 + kind]));
                    }
                }
                self.rotate(&mut qkv[kind], state.position);
            }
            state.keys[index].push(qkv[1].clone());
            state.values[index].push(qkv[2].clone());
            let mut attention = vec![0.0; self.hidden];
            for head in 0..self.heads {
                let kv_start = head / (self.heads / self.kv_heads) * self.head_width;
                let query = &qkv[0][head * self.head_width..(head + 1) * self.head_width];
                let mut scores: Vec<f64> = state.keys[index]
                    .iter()
                    .map(|keys| {
                        query
                            .iter()
                            .zip(&keys[kv_start..kv_start + self.head_width])
                            .map(|(q, k)| q * k)
                            .sum::<f64>()
                            / (self.head_width as f64).sqrt()
                    })
                    .collect();
                let maximum = scores.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                for score in &mut scores {
                    *score = (*score - maximum).exp();
                }
                let denominator: f64 = scores.iter().sum();
                for j in 0..self.head_width {
                    attention[head * self.head_width + j] = scores
                        .iter()
                        .zip(&state.values[index])
                        .map(|(s, v)| s / denominator * v[kv_start + j])
                        .sum();
                }
            }
            for (value, update) in
                residual
                    .iter_mut()
                    .zip(self.project(o[8], self.hidden, &attention))
            {
                *value += update;
            }
            let normalized = self.normalize(&residual, o[1]);
            let gate = self.project(o[9], self.feed, &normalized);
            let up = self.project(o[10], self.feed, &normalized);
            let activated: Vec<_> = gate
                .iter()
                .zip(up)
                .map(|(g, u)| g / (1.0 + (-g).exp()) * u)
                .collect();
            for (value, update) in
                residual
                    .iter_mut()
                    .zip(self.project(o[11], self.hidden, &activated))
            {
                *value += update;
            }
        }
        let logits = self.project(
            self.output,
            self.vocab,
            &self.normalize(&residual, self.norm),
        );
        if !logits.iter().all(|x| x.is_finite()) {
            bail!("non-finite model output");
        }
        state.position += 1;
        Ok(logits)
    }
}

fn hadamard(values: &mut [f64]) {
    let mut half = 1;
    while half < values.len() {
        for block in values.chunks_exact_mut(half * 2) {
            for j in 0..half {
                let (a, b) = (block[j], block[j + half]);
                block[j] = a + b;
                block[j + half] = a - b;
            }
        }
        half *= 2;
    }
    let divisor = (values.len() as f64).sqrt();
    for value in values {
        *value /= divisor;
    }
}

pub(crate) fn greedy(logits: &[f64]) -> Result<usize> {
    ensure!(
        !logits.is_empty() && logits.iter().all(|v| v.is_finite()),
        "invalid decoder logits"
    );
    Ok(logits.iter().enumerate().fold(
        0,
        |best, (index, value)| if *value > logits[best] { index } else { best },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn simple_model() -> Result<Decoder> {
        // Embedding = identity; norm = ones; tied output = identity.
        let weights = [1.0_f32, 0.0, 0.0, 1.0, 1.0, 1.0];
        let bytes = weights
            .iter()
            .flat_map(|x| ((x.to_bits() >> 16) as u16).to_le_bytes())
            .collect();
        Decoder::load("2 0 1 1 2 2 2 10000 0.00001\n0 8 0\nNQ 0", bytes)
    }

    #[test]
    fn bf16_embedding_normalization_projection_and_request_isolation() -> Result<()> {
        let model = simple_model()?;
        let mut first = model.state();
        let mut second = model.state();
        let expected = 1.0 / (0.5_f64 + 0.00001).sqrt();
        let a = model.step(0, &mut first)?;
        let b = model.step(1, &mut second)?;
        assert_eq!(a, [expected, 0.0]);
        assert_eq!(b, [0.0, expected]);
        assert_eq!(greedy(&a)?, 0);
        assert_eq!(greedy(&b)?, 1);
        assert_eq!(model.step(0, &mut first)?, a);
        assert_eq!(second.position, 1);
        Ok(())
    }

    #[test]
    fn malformed_layout_blob_token_and_context_refuse() -> Result<()> {
        for text in ["", "2 0 1 0 2 2 2 10000 0.1", "3 0 1 1 3 2 2 10000 0.1"] {
            assert!(Decoder::load(text, vec![]).is_err());
        }
        assert!(Decoder::load("2 0 1 1 2 2 2 10000 0.1\n0 8 0\nNQ 0", vec![0; 11]).is_err());
        assert!(Decoder::load("2 0 1 1 2 2 2 10000 0.1\n0 8 0\nNQ 1 0 12 1", vec![0; 32]).is_err());
        let model = simple_model()?;
        let mut state = model.state();
        assert!(model.step(2, &mut state).is_err());
        assert_eq!(state.position, 0);
        state.position = CONTEXT;
        assert!(model.step(0, &mut state).is_err());
        assert!(greedy(&[]).is_err());
        assert!(greedy(&[f64::NAN]).is_err());
        assert_eq!(greedy(&[2.0, 2.0, 1.0])?, 0);
        Ok(())
    }

    #[test]
    fn split_half_rotary_position_preserves_norm() -> Result<()> {
        let model = simple_model()?;
        let mut values = [3.0, 4.0];
        model.rotate(&mut values, 1);
        assert!((values[0] - (3.0 * 1_f64.cos() - 4.0 * 1_f64.sin())).abs() < 1e-12);
        assert!((values.iter().map(|v| v * v).sum::<f64>() - 25.0).abs() < 1e-12);
        Ok(())
    }

    #[test]
    fn normalized_hadamard_is_its_own_inverse() {
        let original = [1.0, -2.0, 3.0, 4.0, 0.5, 1.5, -1.0, 2.5];
        let mut values = original;
        hadamard(&mut values);
        hadamard(&mut values);
        for (a, b) in values.iter().zip(original) {
            assert!((a - b).abs() < 1e-12);
        }
    }

    #[test]
    fn every_packed_bit_width_and_superblock_scale_is_decoded() -> Result<()> {
        for bits in 1..=8 {
            let width = 8;
            let stride = 32 + 16 * width * bits / 8;
            let mut bytes = vec![0; stride];
            bytes[..4].copy_from_slice(&2_f32.to_le_bytes());
            bytes[4..8].copy_from_slice(&1_f32.to_le_bytes());
            // Every six-bit multiplier is63, hence scale2 and minimum-1.
            bytes[8..32].fill(255);
            let mask = (1 << bits) - 1;
            for j in 0..width {
                let code = j & mask;
                for bit in 0..bits {
                    bytes[32 + (j * bits + bit) / 8] |=
                        (((code >> bit) & 1) as u8) << ((j * bits + bit) % 8);
                }
            }
            let mut model = simple_model()?;
            model.bytes = bytes;
            model.quant.insert(0, Quant { bits, blocks: 1 });
            model.matrix(0, 1, width)?;
            let (codes, scale, minimum) = model.block(0, width, 0, Quant { bits, blocks: 1 });
            assert_eq!(
                codes,
                (0..width).map(|j| (j & mask) as f64).collect::<Vec<_>>()
            );
            assert_eq!((scale, minimum), (2.0, -1.0));
            let mut expected: Vec<_> = codes.iter().map(|c| 2.0 * c - 1.0).collect();
            hadamard(&mut expected);
            assert_eq!(model.row(0, 1, width, 0), expected);
            let input = [0.0; 8];
            assert_eq!(model.project(0, 1, &input), [0.0]);
        }
        Ok(())
    }
}
