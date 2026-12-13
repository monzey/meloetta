use serde::Serialize;
use std::{
    fs::File,
    io::{self, BufWriter, Write},
    path::Path,
};

pub(super) fn write(path: &Path, snapshot: &impl Serialize) -> io::Result<()> {
    let root = path.parent().expect("snapshot file in workspace root");
    let mut temporary = tempfile::NamedTempFile::new_in(root)?;
    {
        let mut writer = BufWriter::new(temporary.as_file_mut());
        serde_json::to_writer(&mut writer, snapshot)?;
        writer.flush()?;
    }
    temporary.as_file().sync_all()?;
    temporary.persist(path).map_err(|error| error.error)?;
    File::open(root)?.sync_all()
}
