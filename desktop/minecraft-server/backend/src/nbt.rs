//! NBT to and from the typed JSON tree the editor shows (`{ "type": "int", "value": 1 }`),
//! the same shape the `prismarine-nbt` package produced.
use serde_json::{json, Map, Value};

type Result<T> = std::result::Result<T, String>;

const NAMES: [&str; 13] = [
    "end", "byte", "short", "int", "long", "float", "double", "byteArray", "string", "list", "compound", "intArray", "longArray",
];

fn tag_id(name: &str) -> Result<u8> {
    NAMES.iter().position(|n| *n == name).map(|i| i as u8).ok_or_else(|| format!("Unknown NBT type: {name}"))
}

struct Reader<'a> {
    data: &'a [u8],
    at: usize,
    little: bool,
}

impl Reader<'_> {
    fn bytes<const N: usize>(&mut self) -> Result<[u8; N]> {
        let end = self.at + N;
        let mut out: [u8; N] = self.data.get(self.at..end).ok_or("Unexpected end of NBT data")?.try_into().map_err(|_| "Bad NBT")?;
        self.at = end;
        // Work in big-endian everywhere else.
        if self.little {
            out.reverse();
        }
        Ok(out)
    }

    fn length(&mut self) -> Result<usize> {
        let n = i32::from_be_bytes(self.bytes()?);
        // Every element takes at least one byte, so a longer list is damage, not data.
        usize::try_from(n.max(0)).ok().filter(|n| *n <= self.data.len()).ok_or_else(|| "Invalid NBT length".into())
    }

    fn string(&mut self) -> Result<String> {
        let len = usize::from(u16::from_be_bytes(self.bytes()?));
        let raw = self.data.get(self.at..self.at + len).ok_or("Unexpected end of NBT data")?;
        self.at += len;
        cesu8::from_java_cesu8(raw).map(|s| s.into_owned()).map_err(|_| "NBT text is not readable".into())
    }

    fn long(&mut self) -> Result<Value> {
        let n = i64::from_be_bytes(self.bytes()?);
        Ok(json!([(n >> 32) as i32, n as i32]))
    }

    fn payload(&mut self, id: u8, depth: u32) -> Result<Value> {
        if depth > 128 {
            return Err("NBT is nested too deeply".into());
        }
        Ok(match id {
            1 => json!(i8::from_be_bytes(self.bytes()?)),
            2 => json!(i16::from_be_bytes(self.bytes()?)),
            3 => json!(i32::from_be_bytes(self.bytes()?)),
            4 => self.long()?,
            5 => float(f64::from(f32::from_be_bytes(self.bytes()?))),
            6 => float(f64::from_be_bytes(self.bytes()?)),
            7 => {
                let n = self.length()?;
                Value::Array((0..n).map(|_| self.payload(1, depth)).collect::<Result<_>>()?)
            }
            8 => Value::String(self.string()?),
            9 => {
                let [item] = self.bytes::<1>()?;
                let n = self.length()?;
                if item == 0 && n > 0 {
                    return Err("Invalid NBT list".into());
                }
                let kind = NAMES.get(usize::from(item)).ok_or("Unknown NBT type")?;
                let values: Vec<Value> = (0..n).map(|_| self.payload(item, depth + 1)).collect::<Result<_>>()?;
                json!({ "type": kind, "value": values })
            }
            10 => {
                let mut map = Map::new();
                loop {
                    let [child] = self.bytes::<1>()?;
                    if child == 0 {
                        break;
                    }
                    let name = self.string()?;
                    let value = self.payload(child, depth + 1)?;
                    let kind = NAMES.get(usize::from(child)).ok_or("Unknown NBT type")?;
                    map.insert(name, json!({ "type": kind, "value": value }));
                }
                Value::Object(map)
            }
            11 => {
                let n = self.length()?;
                Value::Array((0..n).map(|_| self.payload(3, depth)).collect::<Result<_>>()?)
            }
            12 => {
                let n = self.length()?;
                Value::Array((0..n).map(|_| self.long()).collect::<Result<_>>()?)
            }
            _ => return Err("Unknown NBT type".into()),
        })
    }
}

/// JSON has no NaN or infinity, so those travel as text.
fn float(value: f64) -> Value {
    if value.is_finite() {
        json!(value)
    } else {
        json!(value.to_string())
    }
}

fn number(value: &Value) -> Result<f64> {
    value.as_f64().or_else(|| value.as_str()?.parse().ok()).ok_or_else(|| format!("Not a number: {value}"))
}

fn integer(value: &Value, min: i64, max: i64) -> Result<i64> {
    value.as_i64().filter(|n| (min..=max).contains(n)).ok_or_else(|| format!("{value} is out of range ({min} to {max})"))
}

fn array(value: &Value) -> Result<&Vec<Value>> {
    value.as_array().ok_or_else(|| format!("Expected a list, got {value}"))
}

struct Writer {
    out: Vec<u8>,
    little: bool,
}

impl Writer {
    fn put<const N: usize>(&mut self, mut bytes: [u8; N]) {
        if self.little {
            bytes.reverse();
        }
        self.out.extend_from_slice(&bytes);
    }

    fn length(&mut self, n: usize) -> Result<()> {
        self.put(i32::try_from(n).map_err(|_| "List too long")?.to_be_bytes());
        Ok(())
    }

    fn string(&mut self, s: &str) -> Result<()> {
        let raw = cesu8::to_java_cesu8(s);
        self.put(u16::try_from(raw.len()).map_err(|_| "Text too long")?.to_be_bytes());
        self.out.extend_from_slice(&raw);
        Ok(())
    }

    fn payload(&mut self, id: u8, value: &Value) -> Result<()> {
        match id {
            1 => self.put((integer(value, -128, 127)? as i8).to_be_bytes()),
            2 => self.put((integer(value, i16::MIN.into(), i16::MAX.into())? as i16).to_be_bytes()),
            3 => self.put((integer(value, i32::MIN.into(), i32::MAX.into())? as i32).to_be_bytes()),
            4 => {
                let pair = array(value)?;
                let half = |i: usize| integer(pair.get(i).unwrap_or(&Value::Null), i32::MIN.into(), u32::MAX.into());
                let n = ((half(0)? as u64) << 32) | u64::from(half(1)? as u32);
                self.put(n.to_be_bytes());
            }
            5 => self.put((number(value)? as f32).to_be_bytes()),
            6 => self.put(number(value)?.to_be_bytes()),
            7 | 11 | 12 => {
                let items = array(value)?;
                self.length(items.len())?;
                let item = match id {
                    7 => 1,
                    11 => 3,
                    _ => 4,
                };
                for v in items {
                    self.payload(item, v)?;
                }
            }
            8 => self.string(value.as_str().ok_or("Expected text")?)?,
            9 => {
                let item = tag_id(value["type"].as_str().ok_or("List without a type")?)?;
                let items = array(&value["value"])?;
                self.out.push(item);
                self.length(items.len())?;
                for v in items {
                    self.payload(item, v)?;
                }
            }
            10 => {
                for (name, tag) in value.as_object().ok_or("Expected a compound")? {
                    let child = tag_id(tag["type"].as_str().ok_or("Tag without a type")?)?;
                    self.out.push(child);
                    self.string(name)?;
                    self.payload(child, &tag["value"])?;
                }
                self.out.push(0);
            }
            _ => return Err("Unknown NBT type".into()),
        }
        Ok(())
    }
}

fn read_root(data: &[u8], little: bool) -> Result<Value> {
    let mut r = Reader { data, at: 0, little };
    if r.bytes::<1>()? != [10] {
        return Err("Not an NBT file".into());
    }
    let name = r.string()?;
    let value = r.payload(10, 0)?;
    if r.at != data.len() {
        return Err("Unexpected data after NBT".into());
    }
    Ok(json!({ "type": "compound", "name": name, "value": value }))
}

/// Returns the tree and the format: `big` (Java), `little`, or `littleHeader` (Bedrock `level.dat`).
pub fn read(data: &[u8]) -> Result<(Value, &'static str)> {
    if let Ok(tree) = read_root(data, false) {
        return Ok((tree, "big"));
    }
    if let Ok(tree) = read_root(data, true) {
        return Ok((tree, "little"));
    }
    if let Ok(tree) = read_root(data.get(8..).unwrap_or_default(), true) {
        return Ok((tree, "littleHeader"));
    }
    Err("Could not read this file as NBT".into())
}

/// `original` supplies the Bedrock header version.
pub fn write(tree: &Value, format: &str, original: &[u8]) -> Result<Vec<u8>> {
    let mut w = Writer { out: Vec::new(), little: format != "big" };
    w.out.push(10);
    w.string(tree["name"].as_str().unwrap_or(""))?;
    w.payload(10, &tree["value"])?;
    if format != "littleHeader" {
        return Ok(w.out);
    }
    let mut out = original.get(..4).ok_or("Missing header")?.to_vec();
    out.extend_from_slice(&u32::try_from(w.out.len()).map_err(|_| "Too large")?.to_le_bytes());
    out.extend_from_slice(&w.out);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Value {
        let t = |kind: &str, value: Value| json!({ "type": kind, "value": value });
        json!({ "type": "compound", "name": "", "value": { "Data": t("compound", json!({
            "b": t("byte", json!(-1)), "s": t("short", json!(300)), "i": t("int", json!(-70000)),
            "l": t("long", json!([-1, 5])), "f": t("float", json!(1.5)), "d": t("double", json!(2.25)),
            "text": t("string", json!("héllo 🌍")), "bytes": t("byteArray", json!([1, -2])),
            "ints": t("intArray", json!([3])), "longs": t("longArray", json!([[0, 1]])),
            "list": t("list", json!({ "type": "int", "value": [1, 2] })),
            "empty": t("list", json!({ "type": "end", "value": [] })),
        })) } })
    }

    #[test]
    fn round_trips_in_both_byte_orders() {
        for format in ["big", "little"] {
            let bytes = write(&sample(), format, &[]).unwrap();
            let (tree, found) = read(&bytes).unwrap();
            assert_eq!((tree, found), (sample(), format));
        }
    }

    #[test]
    fn refuses_damage_and_values_that_do_not_fit() {
        assert!(read(b"not nbt").is_err());
        assert!(read(&write(&sample(), "big", &[]).unwrap()[..20]).is_err());
        let mut bad = sample();
        bad["value"]["Data"]["value"]["b"]["value"] = json!(500);
        assert!(write(&bad, "big", &[]).is_err());
    }
}
