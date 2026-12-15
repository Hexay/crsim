//! A synthetic content set end to end: served files through a folder source, the cache, decoding,
//! the load model, EXT linking with an operator, a patch table, an embedded action and the export.

use serde_json::{Value as Json, json};

use crate::build;
use crate::cache::{AssetCache, sha1_hex};
use crate::game_files::{GameFiles, encode};
use crate::schema::Schema;
use crate::source::AssetSource;
use crate::testdir::TestDir;
use crate::versions::DataVersion;

const SCHEMA: &str = r#"{
 "format": 1, "client_version": "t", "ext_link": "deferred",
 "type_tokens": {"CHARACTER": 34, "BUILDING": 35, "ACTION": 133},
 "registrations": [
  {"kind": "table", "id": 34, "files": ["csv_logic/characters.csv"]},
  {"kind": "table", "id": 144, "files": ["csv_logic/patches.toml"]}],
 "patch_targets": {"144": 34}, "spell_tables": [], "combined_characters": [34, 35],
 "reference_tables": {}, "array_read_csv_columns": {"34": ["Tags"]},
 "export_tables": {"characters": "34"},
 "global_id_types": {"characters": "Character"},
 "table_classes": {"34": ["logic.data.LogicCharacterData"], "133": ["logic.data.LogicActionData"]},
 "classes": {
  "logic.data.LogicCharacterData": {"parent": null, "key": null, "classtype": null, "tables": [34],
   "refs": {"OnDeath": "logic.data.LogicActionData"}},
  "logic.data.LogicActionData": {"parent": null, "key": "ClassType", "classtype": null, "tables": [133],
   "refs": {}}},
 "loader_kinds": {"logic.data.LogicActionData": {"133": {"Damage": "int"}}}
}"#;

const FILES: &[(&str, &str)] = &[
    (
        "csv_logic/characters.csv",
        "Name,Hitpoints,Tags,Speed\r\nString,int,String,float\r\nKnight,1000,a,60\r\n,,b,\r\nGiant,3000,,45.5\r\n",
    ),
    (
        "csv_logic/global_ids_oldformat.csv",
        "Id,Name,Type\nint,String,String\n7,Knight,Character\n",
    ),
    (
        "csv_logic/patches.toml",
        "[BigKnight]\nBase = \"Knight\"\nHitpoints = [\"+\", 1]\n",
    ),
    (
        "csv_logic/extra.toml",
        "[EXT.MiniKnight]\nBase = \"CHARACTER.Knight\"\nHitpoints = [\"%\", 50]\n\
         [CHARACTER.Giant]\nOnDeath = { Name = \"Boom\", Damage = 9 }\nSpeed = 2\n",
    ),
    (
        "data_manifest.toml",
        "[m1]\nPath = \"csv_logic/extra.toml\"\n",
    ),
    ("tilemaps/arena.csv", "a,b\n1,2\n"),
    ("sc/ignored.sc", "not read"),
];

fn serve(root: &std::path::Path, sha: &str) {
    let dir = root.join(sha);
    let mut listed = Vec::new();
    for (path, text) in FILES {
        let served = encode(text.as_bytes());
        let file = dir.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, &served).unwrap();
        listed.push(json!({"file": path, "sha": sha1_hex(&served)}));
    }
    let fingerprint = json!({"sha": sha, "version": "1.2.3", "files": listed});
    std::fs::write(dir.join("fingerprint.json"), fingerprint.to_string()).unwrap();
}

#[test]
fn synthetic_set_end_to_end() {
    let dir = TestDir::new("pipeline");
    let sha = "0123456789abcdef0123456789abcdef01234567";
    serve(&dir.path().join("cdn"), sha);
    let source = AssetSource::Folder(dir.path().join("cdn"));
    let cache = AssetCache::new(dir.path().join("cache"));
    let schema = Schema::parse(SCHEMA.as_bytes()).unwrap();
    let version = DataVersion {
        version: "9.9.9".into(),
        client_version: "t".into(),
        content_sha: sha.into(),
        logic_of: None,
    };
    let files = GameFiles::fetch(&version, &source, &cache, None).unwrap();
    assert!(files.text("sc/ignored.sc").is_none());
    assert_eq!(files.tile_maps().count(), 1);
    let docs = build::decode(&files, &schema).unwrap();
    let names: Vec<&str> = docs.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["characters", "actions"]);
    let text = &docs[0].1;
    assert!(
        text.starts_with(
            "{\n \"table\": \"characters\",\n \"id\": 34,\n \"version\": \"9.9.9\",\n"
        )
    );
    assert!(text.ends_with("}\n"));
    let chars: Json = serde_json::from_str(text).unwrap();
    let rows = chars["rows"].as_object().unwrap();
    let order: Vec<&str> = rows.keys().map(String::as_str).collect();
    assert_eq!(order, ["Knight", "Giant", "MiniKnight", "BigKnight"]);
    let knight = &rows["Knight"];
    assert_eq!(knight["global_id"], 7);
    assert_eq!(knight["class"], "LogicCharacterData");
    assert_eq!(
        knight["columns"],
        json!({"Hitpoints": 1000, "Name": "Knight", "Speed": 60.0, "Tags": ["a", "b"]})
    );
    assert_eq!(rows["MiniKnight"]["columns"]["Hitpoints"], 500);
    assert_eq!(rows["MiniKnight"]["columns"]["Tags"], json!(["a", "b"]));
    assert_eq!(rows["BigKnight"]["columns"]["Hitpoints"], 1001);
    assert_eq!(rows["BigKnight"]["index"], 3);
    assert_eq!(rows["Giant"]["columns"]["Speed"], 2.0);
    assert_eq!(
        rows["Giant"]["global_id"],
        crate::export::fnv1a32("CharacterGiant")
    );
    let actions: Json = serde_json::from_str(&docs[1].1).unwrap();
    assert_eq!(
        actions["actions"]["Boom"]["fields"],
        json!({"Damage": 9, "Name": "Boom"})
    );
    assert_eq!(
        actions["references"],
        json!([["34", "Giant", "OnDeath", null, "Boom", "inline"]])
    );
    let giant = &rows["Giant"]["columns"]["OnDeath"];
    assert_eq!(giant["Name"], "Boom");
}
