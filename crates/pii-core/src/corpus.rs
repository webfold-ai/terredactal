//! Original standard-library implementations of the corpus algorithm contracts.
//!
//! RE-PAIR follows repeated most-frequent adjacent-pair substitution (Larsson and
//! Moffat, 1999). The byte model uses interpolated modified Kneser-Ney discounts
//! (Chen and Goodman, 1998), retaining the existing order-eight calibration policy.
use std::collections::BTreeMap;

const ORDER: usize = 8;
type Distribution = BTreeMap<u8, u64>;
type Contexts = BTreeMap<Vec<u8>, Distribution>;
type Rule = (u16, u16, u16);

pub(crate) fn repair(input: &[u8], limit: usize) -> (Vec<u16>, Vec<Rule>) {
    let mut stream: Vec<_> = input.iter().copied().map(u16::from).collect();
    let mut grammar = Vec::new();
    for symbol in 256..u16::MAX {
        if grammar.len() == limit {
            break;
        }
        let mut frequencies = BTreeMap::<(u16, u16), usize>::new();
        for pair in stream.windows(2) {
            *frequencies.entry((pair[0], pair[1])).or_default() += 1;
        }
        // Lexicographically greatest pair wins equal-frequency ties, as before.
        let Some((frequency, pair)) = frequencies.into_iter().map(|(pair, n)| (n, pair)).max()
        else {
            break;
        };
        if frequency < 2 {
            break;
        }
        grammar.push((symbol, pair.0, pair.1));
        let mut source = stream.into_iter().peekable();
        stream = Vec::new();
        while let Some(left) = source.next() {
            if left == pair.0 && source.peek() == Some(&pair.1) {
                source.next();
                stream.push(symbol);
            } else {
                stream.push(left);
            }
        }
    }
    (stream, grammar)
}

pub(crate) struct KnModel {
    levels: Vec<Contexts>,
    unigram: [u64; 256],
    discounts: [f64; 3],
}

fn discount_estimates(histogram: [u64; 4]) -> [f64; 3] {
    let [a, b, c, d] = histogram.map(|count| count as f64);
    if a == 0.0 || b == 0.0 {
        return [0.75; 3];
    }
    let ratio = a / (a + 2.0 * b);
    let one = (1.0 - 2.0 * ratio * b / a).clamp(0.0, 0.95);
    let two = if c == 0.0 {
        one
    } else {
        (2.0 - 3.0 * ratio * c / b).clamp(0.0, 1.95)
    };
    let many = if d == 0.0 {
        two
    } else {
        (3.0 - 4.0 * ratio * d / c).clamp(0.0, 2.95)
    };
    [one, two, many]
}

pub(crate) fn build_kn(input: &[u8]) -> KnModel {
    // Collect raw context/continuation occurrences by order. Build shorter-order
    // continuation distributions from distinct preceding extensions, not raw counts.
    let mut raw = vec![Contexts::new(); ORDER + 1];
    for length in 1..=ORDER {
        for gram in input.windows(length + 1) {
            *raw[length]
                .entry(gram[..length].to_vec())
                .or_default()
                .entry(gram[length])
                .or_default() += 1;
        }
    }
    let mut unigram = [0; 256];
    for distribution in raw[1].values() {
        for &byte in distribution.keys() {
            unigram[usize::from(byte)] += 1;
        }
    }
    let mut histogram = [0; 4];
    for &count in raw[ORDER].values().flat_map(BTreeMap::values) {
        if (1..=4).contains(&count) {
            histogram[(count - 1) as usize] += 1;
        }
    }
    let mut levels = vec![Contexts::new(); ORDER + 1];
    for length in 1..ORDER {
        for (extended, distribution) in &raw[length + 1] {
            let target = levels[length].entry(extended[1..].to_vec()).or_default();
            for &byte in distribution.keys() {
                *target.entry(byte).or_default() += 1;
            }
        }
    }
    levels[ORDER] = std::mem::take(&mut raw[ORDER]);
    KnModel {
        levels,
        unigram,
        discounts: discount_estimates(histogram),
    }
}

pub(crate) fn prob_mkn(model: &KnModel, context: &[u8], next: u8) -> f64 {
    let total: u64 = model.unigram.iter().sum();
    let mut probability = (model.unigram[usize::from(next)] as f64 + 1.0) / (total as f64 + 256.0);
    for length in 1..=context.len().min(ORDER) {
        let Some(distribution) = model.levels[length].get(&context[context.len() - length..])
        else {
            continue;
        };
        let mut mass = 0_u64;
        let mut returned = 0.0;
        for &count in distribution.values() {
            mass += count;
            returned += model.discounts[count.min(3) as usize - 1];
        }
        if mass == 0 {
            continue;
        }
        let observed = distribution.get(&next).copied().unwrap_or(0);
        let discounted = if observed == 0 {
            0.0
        } else {
            (observed as f64 - model.discounts[observed.min(3) as usize - 1]).max(0.0)
        };
        probability = (returned * probability + discounted) / mass as f64;
    }
    probability
}
