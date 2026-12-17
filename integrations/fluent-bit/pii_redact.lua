-- pii-svc redaction for the Fluent Bit `lua` filter: fail closed.
--
-- One call per record. The record's `message` goes to POST $PII_SVC_URL/redact as {"text": ...}; on
-- an answer with pii-svc's RedactResponse shape (a string redacted_text and an array findings) the
-- record's `message` is replaced and the record continues (return 1). Every other path returns -1:
-- the record is dropped, never shipped unredacted. `protected_mode on` in the config makes a Lua
-- error drop the record as well.
--
-- The HTTP call is `curl` through io.popen: Fluent Bit's Lua has no HTTP client. The request body
-- and the Authorization header go through a temp file each, so the token never appears on a
-- command line. Needs curl on PATH.

-- Diagnostics: with PII_REDACT_DEBUG set to a writable path, every decision is appended there
-- (one line each, no token, no message text). The proof reads it when a step fails.
local DEBUG_PATH = os.getenv('PII_REDACT_DEBUG')
local function log(line)
  if not DEBUG_PATH then
    return
  end
  local f = io.open(DEBUG_PATH, 'a')
  if f then
    f:write(os.date('!%Y-%m-%dT%H:%M:%SZ'), ' ', line, '\n')
    f:close()
  end
end
if DEBUG_PATH then
  log(('load: io=%s io.popen=%s io.open=%s os.getenv=%s os.tmpname=%s os.date=%s'):format(
    type(io), type(io and io.popen), type(io and io.open), type(os.getenv), type(os.tmpname), type(os.date)))
  local probe = io.popen and io.popen("curl --version 2>&1 | head -1")
  if probe then
    log('load: curl: ' .. tostring(probe:read('*a')):gsub('%s+$', '') .. ' close=' .. tostring(probe:close()))
  end
end

local function json_escape(s)
  return (s:gsub('[%c"\\]', function(c)
    local map = { ['"'] = '\\"', ['\\'] = '\\\\', ['\n'] = '\\n', ['\r'] = '\\r', ['\t'] = '\\t' }
    if map[c] then
      return map[c]
    end
    return string.format('\\u%04x', c:byte())
  end))
end

-- Decodes the JSON string literal that starts at s[pos] (s[pos] == '"'). Returns the value and the
-- index just after the closing quote, or nil on a malformed literal.
local function json_string(s, pos)
  local out, i = {}, pos + 1
  local simple = { n = '\n', t = '\t', r = '\r', b = '\b', f = '\f', ['"'] = '"', ['\\'] = '\\', ['/'] = '/' }
  while i <= #s do
    local c = s:sub(i, i)
    if c == '"' then
      return table.concat(out), i + 1
    end
    if c == '\\' then
      local n = s:sub(i + 1, i + 1)
      if simple[n] then
        out[#out + 1] = simple[n]
        i = i + 2
      elseif n == 'u' then
        local cp = tonumber(s:sub(i + 2, i + 5), 16)
        i = i + 6
        if cp and cp >= 0xD800 and cp <= 0xDBFF and s:sub(i, i + 1) == '\\u' then
          local lo = tonumber(s:sub(i + 2, i + 5), 16)
          if lo and lo >= 0xDC00 and lo <= 0xDFFF then
            cp = 0x10000 + (cp - 0xD800) * 0x400 + (lo - 0xDC00)
            i = i + 6
          end
        end
        if not cp then
          return nil
        end
        local b = {}
        if cp < 0x80 then
          b[1] = string.char(cp)
        elseif cp < 0x800 then
          b[1], b[2] = string.char(0xC0 + math.floor(cp / 0x40)), string.char(0x80 + cp % 0x40)
        elseif cp < 0x10000 then
          b[1] = string.char(0xE0 + math.floor(cp / 0x1000))
          b[2] = string.char(0x80 + math.floor(cp / 0x40) % 0x40)
          b[3] = string.char(0x80 + cp % 0x40)
        else
          b[1] = string.char(0xF0 + math.floor(cp / 0x40000))
          b[2] = string.char(0x80 + math.floor(cp / 0x1000) % 0x40)
          b[3] = string.char(0x80 + math.floor(cp / 0x40) % 0x40)
          b[4] = string.char(0x80 + cp % 0x40)
        end
        out[#out + 1] = table.concat(b)
      else
        return nil
      end
    else
      out[#out + 1] = c
      i = i + 1
    end
  end
  return nil
end

-- RedactResponse shape: {"redacted_text": "...", "findings": [...]}. Returns redacted_text or nil.
local function parse_response(s)
  local a, b = s:find('^{%s*"redacted_text"%s*:%s*"')
  if not a then
    return nil
  end
  local value, nxt = json_string(s, b)
  if not value then
    return nil
  end
  if not s:sub(nxt):match('^%s*,%s*"findings"%s*:%s*%[') then
    return nil
  end
  if not s:match('%]%s*}$') then
    return nil
  end
  return value
end

local temp_counter = 0
local function tempname()
  if os.tmpname then
    return os.tmpname()
  end
  temp_counter = temp_counter + 1
  return '/tmp/pii_redact_' .. tostring(os.time()) .. '_' .. tostring(temp_counter)
end

local function write_temp(text)
  local path = tempname()
  local f = io.open(path, 'w')
  if not f then
    return nil
  end
  f:write(text)
  f:close()
  return path
end

function redact(tag, ts, record)
  local base = os.getenv('PII_SVC_URL')
  if not base or base == '' then
    log('drop: PII_SVC_URL is not set')
    return -1, 0, nil
  end
  if type(record) ~= 'table' or type(record['message']) ~= 'string' then
    local keys = {}
    if type(record) == 'table' then
      for k, v in pairs(record) do keys[#keys + 1] = tostring(k) .. ':' .. type(v) end
    end
    log('drop: no string message (record is ' .. type(record) .. '; keys: ' .. table.concat(keys, ',') .. ')')
    return -1, 0, nil
  end
  local body = write_temp('{"text":"' .. json_escape(record['message']) .. '"}')
  if not body then
    log('drop: could not write the request body to a temp file')
    return -1, 0, nil
  end
  local cmd = "curl -s -m 10 -X POST -H 'content-type: application/json' -d @" .. body
  local token = os.getenv('PII_SVC_TOKEN') or ''
  local header
  if token ~= '' then
    header = write_temp('Authorization: Bearer ' .. token)
    if not header then
      os.remove(body)
      return -1, 0, nil
    end
    cmd = cmd .. ' -H @' .. header
  end
  cmd = cmd .. " '" .. base:gsub('/+$', '') .. "/redact'"
  if not io.popen then
    log('drop: io.popen is not available in this Lua runtime')
    os.remove(body)
    if header then os.remove(header) end
    return -1, 0, nil
  end
  local h = io.popen(cmd)
  local out, ok
  if h then
    out = h:read('*a')
    ok = h:close()
  end
  os.remove(body)
  if header then
    os.remove(header)
  end
  if not h then
    log('drop: io.popen returned nothing')
    return -1, 0, nil
  end
  if not ok then
    log('drop: curl did not exit cleanly; its output was ' .. #out .. ' bytes: ' .. tostring(out):sub(1, 120))
    return -1, 0, nil
  end
  local redacted = parse_response(out)
  if not redacted then
    log('drop: the answer is not a RedactResponse; it was: ' .. tostring(out):sub(1, 120))
    return -1, 0, nil
  end
  log('ok: message redacted')
  record['message'] = redacted
  return 1, ts, record
end

-- Test hook: with PII_REDACT_LUA_TEST set, the helpers above become reachable (lua5.1 -e '...'),
-- so the parsing can be unit-tested without Fluent Bit. Unset, the filter exposes only `redact`.
if os.getenv('PII_REDACT_LUA_TEST') then
  _G.pii_redact_test = { json_escape = json_escape, json_string = json_string, parse_response = parse_response }
end
