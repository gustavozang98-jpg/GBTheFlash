"""Exercita o editor INI do Tauri e o interpretador F10 sem abrir o jogo."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]


def read(path):
    return (ROOT / path).read_text(encoding="utf-8-sig")


def main():
    with tempfile.TemporaryDirectory(prefix="portgb-opcoes-") as tmp:
        work = Path(tmp)
        rust = read("launcher/src-tauri/src/main.rs")
        editor = rust[rust.index("fn ini_values("):rust.index("fn write_atomic(")]
        hle = read("engine/crates/gbtheflash-hle/src/settings.rs")
        parser = hle[hle.index("fn parse(s: &Setting,"):].split("\n}", 1)[0] + "\n}"
        (work / "catalog.rs").write_text(read("engine/crates/gbtheflash-game/src/settings.rs"), encoding="utf8")
        rows = []
        for schema, section in (("f10", "picture"), ("inicializacao", "inicializacao")):
            definitions = json.loads(read(f"launcher/src/schema-{schema}.json"))
            assert len({d["key"] for d in definitions}) == len(definitions)
            for d in definitions:
                assert len(set(d["choices"])) == len(d["choices"]) > 0, d["key"]
                part = "" if d.get("file") == "options" else section
                rows.extend((part, d["key"], v) for v in d["choices"])
            print(schema, len(definitions), "opções,", sum(len(d["choices"]) for d in definitions), "valores")
        (work / "values.tsv").write_text("\n".join("\t".join(row) for row in rows), encoding="utf8")
        for filename in ("settings.ini", "gbtheflash.ini", "options.ini"):
            (work / filename).write_text(read("distribution/defaults/" + filename), encoding="utf8")
        harness = """
mod catalog;
use catalog::{Setting, Target, SETTINGS};
use std::collections::HashMap;
type Pick = Option<usize>;
""" + parser + editor + """
fn main() {
    let mut failures = 0;
    for row in include_str!("values.tsv").lines() {
        let mut fields = row.split('\\t');
        let section = fields.next().unwrap();
        let key = fields.next().unwrap();
        let value = fields.next().unwrap();
        let input = match section {
            "picture" => include_str!("settings.ini"),
            "" => include_str!("options.ini"),
            _ => include_str!("gbtheflash.ini"),
        };
        let changes = HashMap::from([(key.to_string(), value.to_string())]);
        let output = update_ini_in(input, &changes, section);
        let saved = ini_values_in(&output, section);
        assert_eq!(saved[key], value, "{key}");
        let mut expected = ini_values_in(input, section);
        expected.extend(changes);
        assert_eq!(saved, expected, "{key}");
        if section == "picture" {
            let setting = SETTINGS.iter().find(|s| s.key == key).unwrap();
            if parse(setting, &saved[key]).is_none() {
                eprintln!("F10 rejeitou {key} = {value}");
                failures += 1;
            }
        }
    }
    assert_eq!(failures, 0);
}
"""
        (work / "audit.rs").write_text(harness, encoding="utf8")
        subprocess.run(["rustc", "+1.98.1", "--edition=2024", "-Adead_code", "audit.rs"], cwd=work, check=True)
        subprocess.run([work / ("audit.exe" if os.name == "nt" else "audit")], cwd=work, check=True)
        if sys.platform == "win32":
            subprocess.run([sys.executable, ROOT / "runtime-scripts/coletar.py", "--pid", str(os.getpid()),
                            "--amostras", "1", "--pasta", work], check=True)
            sample = json.loads(next(work.glob("coleta-*.jsonl")).read_text("utf8"))
            assert sample["pid"] == os.getpid() and sample["working_set_bytes"] > 0
        print("OK. Gravação e releitura em memória, interpretação F10 e coleta local no Windows.")
        print("Este teste não verifica renderização ou funcionamento dentro de uma partida.")


if __name__ == "__main__":
    main()
