use campfire_store::internals::TestDir;

use campfire_package_format::{PackageReads, PackageSource};

use super::*;

fn path(text: &str) -> PackagePath {
    PackagePath::parse(text).unwrap()
}

#[test]
fn a_writer_writes_each_file_and_their_index_in_path_order() {
    let test_dir = TestDir::new();
    let write = |dir: &str, order: [(&str, &[u8]); 2]| {
        let mut writer = PackageWriter::create(&test_dir.path(dir)).unwrap();
        for (at, bytes) in order {
            writer.write(path(at), bytes).unwrap();
        }
        writer.finish().unwrap().fingerprint
    };
    let fingerprint = write("one", [("data/b.toml", b"b"), ("a.txt", b"aa")]);
    assert_eq!(test_dir.read("one/data/b.toml"), b"b");
    assert_eq!(test_dir.read("one/a.txt"), b"aa");
    // The tag's line, then the rows in path order: `a.txt` before `data/b.toml`.
    let hex = ContentHash::of;
    let index = format!(
        "campfire/package-index/v2\n{} 2 a.txt\n{} 1 data/b.toml\n",
        hex(b"aa"),
        hex(b"b")
    )
    .into_bytes();
    assert_eq!(test_dir.read("one/package.index"), index);
    assert_eq!(fingerprint, PackageFingerprint::of(&index));
    assert_eq!(
        PackageDir::new(test_dir.path("one"))
            .files()
            .unwrap()
            .fingerprint(),
        fingerprint
    );
    // The same files written in another order are the same package.
    assert_eq!(
        write("two", [("a.txt", b"aa"), ("data/b.toml", b"b")]),
        fingerprint
    );
    assert_eq!(test_dir.read("two/package.index"), index);

    // A file of the bytes of one written before is its row alone: the package holds the first
    // path written of those bytes, here `c/d.txt`, not the directory of `a/e.txt`; the index
    // lists each path, as a writer of copies would, and each reads the bytes.
    let mut once = PackageWriter::create(&test_dir.path("four")).unwrap();
    for (at, bytes) in [
        ("data/b.toml", &b"b"[..]),
        ("c/d.txt", b"aa"),
        ("a/e.txt", b"aa"),
    ] {
        once.write(path(at), bytes).unwrap();
    }
    let fingerprint = once.finish().unwrap().fingerprint;
    assert_eq!(test_dir.names("four"), ["c", "data", "package.index"]);
    assert_eq!(test_dir.read("four/c/d.txt"), b"aa");
    let rows = format!(
        "campfire/package-index/v2\n{aa} 2 a/e.txt\n{aa} 2 c/d.txt\n{} 1 data/b.toml\n",
        hex(b"b"),
        aa = hex(b"aa")
    );
    assert_eq!(test_dir.read("four/package.index"), rows.as_bytes());
    let files = PackageDir::new(test_dir.path("four")).files().unwrap();
    assert_eq!(files.fingerprint(), fingerprint);
    assert_eq!(files.read_file(&path("a/e.txt")).unwrap(), b"aa");

    // A path written twice, of other bytes or the same, is refused before any write, and a
    // directory that is there is refused.
    let mut twice = PackageWriter::create(&test_dir.path("three")).unwrap();
    twice.write(path("a.txt"), b"1").unwrap();
    for bytes in [b"2", b"1"] {
        assert!(matches!(
            twice.write(path("a.txt"), bytes),
            Err(WriteError::Package(ContentError::Repeated(at))) if at == path("a.txt")
        ));
    }
    // The refused writes keep no row and mark no bytes as written: a file of the bytes of the
    // refused `2` is written, and the index lists `a.txt` as its first write.
    twice.write(path("b.txt"), b"2").unwrap();
    assert_eq!(test_dir.read("three/a.txt"), b"1");
    assert_eq!(test_dir.read("three/b.txt"), b"2");
    twice.finish().unwrap();
    let rows = format!(
        "campfire/package-index/v2\n{} 1 a.txt\n{} 1 b.txt\n",
        hex(b"1"),
        hex(b"2")
    );
    assert_eq!(test_dir.read("three/package.index"), rows.as_bytes());
    assert!(matches!(
        PackageWriter::create(&test_dir.path("one")),
        Err(WriteError::CreateDir(_))
    ));
}

#[test]
fn a_written_package_keeps_the_files_a_load_reads_and_reads_none_back() {
    let test_dir = TestDir::new();
    let mut writer = PackageWriter::create(&test_dir.path("kept")).unwrap();
    // A manifest, a data file and a map's file, which a load reads, and a model, which none
    // does; a second map's file of the model's bytes, and a texture of the data file's.
    let files: [(&str, &[u8]); 6] = [
        ("manifest.toml", b"name = 'kept'"),
        ("data/a.toml", b"a = 1"),
        ("map/m/map.toml", b"size = 4"),
        ("client/x.glb", b"glTF"),
        ("map/n/heights.bin", b"glTF"),
        ("client/y.ktx2", b"a = 1"),
    ];
    for (at, bytes) in files {
        writer.write(path(at), bytes).unwrap();
    }
    let WrittenPackage {
        fingerprint,
        source,
    } = writer.finish().unwrap();
    // The directory goes: what follows reads the kept bytes alone.
    assert_eq!(
        source.read_index().unwrap(),
        test_dir.read("kept/package.index")
    );
    test_dir.remove("kept");
    // It holds each row and its index by name, and no other path.
    let asked = [
        "package.index",
        "manifest.toml",
        "client/x.glb",
        "client/y.ktx2",
        "map/n/heights.bin",
        "data/b.toml",
    ]
    .map(path);
    assert_eq!(
        source.holds(&mut asked.iter()).unwrap(),
        [true, true, true, true, true, false]
    );
    // Each file a load reads is read as written, by any row of its bytes: the model's row reads
    // the bytes the second map's file kept, and the texture's the data file's.
    for (at, bytes) in files {
        let size = u64::try_from(bytes.len()).unwrap();
        assert_eq!(source.read(&path(at), size).unwrap(), bytes, "{at}");
    }
    // A file of bytes no load reads is missing, a row read at another size changed, and a path
    // of no row missing.
    let mut alone = PackageWriter::create(&test_dir.path("alone")).unwrap();
    alone.write(path("manifest.toml"), b"m").unwrap();
    alone.write(path("client/x.glb"), b"glTF").unwrap();
    let alone = alone.finish().unwrap().source;
    let read = |at: &str, size| alone.read(&path(at), size);
    assert!(
        matches!(read("client/x.glb", 4), Err(ContentError::Missing { path: at }) if at == path("client/x.glb"))
    );
    assert!(
        matches!(read("manifest.toml", 2), Err(ContentError::Changed { path: at }) if at == path("manifest.toml"))
    );
    assert!(matches!(
        read("data/b.toml", 1),
        Err(ContentError::Missing { .. })
    ));
    // A load of the kept source is the written package's, of its fingerprint, and reads a map's
    // file on demand.
    let loaded = PackageFiles::read(Box::new(source)).unwrap();
    assert_eq!(loaded.fingerprint(), fingerprint);
    assert_eq!(loaded.read_text(&path("data/a.toml")).unwrap(), "a = 1");
    let reader = loaded.into_reader();
    // The load read the manifest's 13 bytes and the data file's 5, each once.
    let reads = |files, bytes, again| PackageReads {
        files,
        bytes,
        again,
    };
    assert_eq!(reader.reads(), reads(2, 13 + 5, 0));
    assert_eq!(
        reader.read_file(&path("map/m/map.toml")).unwrap(),
        b"size = 4"
    );
    assert!(matches!(
        reader.read_file(&path("client/x.glb")),
        Ok(bytes) if bytes == b"glTF"
    ));
    // The map's 8 bytes and the model's 4 are first reads; the data file's again is a read again.
    assert_eq!(reader.reads(), reads(4, 18 + 8 + 4, 0));
    reader.read_file(&path("data/a.toml")).unwrap();
    assert_eq!(reader.reads(), reads(5, 30 + 5, 1));
}
