use std::io::{BufReader, BufWriter, Read, Write};

use serde::{Serialize, de::DeserializeOwned};

use crate::Error;

pub fn read<T: DeserializeOwned>(reader: impl Read) -> Result<T, Error> {
    let reader = BufReader::new(reader);
    Ok(yaml_serde::from_reader(reader)?)
}

pub fn write<T: Serialize>(writer: impl Write, record: &T) -> Result<(), Error> {
    let mut writer = BufWriter::new(writer);
    yaml_serde::to_writer(&mut writer, record)?;
    writer.flush()?;
    Ok(())
}

#[cfg(test)]
mod test {
    use std::io::{self, Write};

    use serde::Serialize;

    use super::write;
    use crate::{
        DataFormat, Error, read_record_from_reader, read_records_from_reader,
        write_records_to_writer,
    };

    /// Writer that succeeds on every write but fails on flush, so a
    /// correct implementation must surface the flush error instead of
    /// silently swallowing it during drop.
    struct FlushFailingWriter {
        inner: Vec<u8>,
    }

    impl Write for FlushFailingWriter {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.inner.extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Err(io::Error::other("flush failed"))
        }
    }

    #[derive(Serialize)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[test]
    fn test_yaml_records_round_trip() -> Result<(), Error> {
        let records = [
            serde_json::json!({"name": "null", "values": [1, 2]}),
            serde_json::json!({"name": "first\nsecond", "values": []}),
        ];
        let mut bytes = Vec::new();
        write_records_to_writer(&mut bytes, &records, DataFormat::Yaml)?;
        let result: Vec<serde_json::Value> =
            read_records_from_reader(bytes.as_slice(), DataFormat::Yaml)?;
        assert_eq!(result, records);
        Ok(())
    }

    #[test]
    fn test_invalid_yaml_preserves_location() {
        let input = b"values: [1, 2";
        let result = read_record_from_reader::<serde_json::Value>(&input[..], DataFormat::Yaml);
        assert!(matches!(result, Err(Error::Yaml(err)) if err.location().is_some()));
    }

    #[test]
    fn test_write_flush_error_propagates() {
        let writer = FlushFailingWriter { inner: Vec::new() };
        let result = write(writer, &Point { x: 1, y: 2 });
        assert!(
            matches!(result, Err(Error::Io(_))),
            "expected flush error to propagate, got {result:?}"
        );
    }
}
