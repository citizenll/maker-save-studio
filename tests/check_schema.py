"""Offline verification against the local A2UI repository. Requires jsonschema 4.x."""
import json
import sys
from pathlib import Path

from jsonschema import Draft202012Validator
from referencing import Registry, Resource

def read(p):
    return json.loads(p.read_text(encoding="utf-8-sig"))

root = Path(__file__).resolve().parents[1]
spec = Path(sys.argv[1]) / "specification/v1_0/json"
envelope = read(spec / "agent_to_renderer.json")
common = read(spec / "common_types.json")
schema = read(root / "protocol/save-studio.schema.json")
Draft202012Validator.check_schema(schema)
registry = Registry().with_resources([(v["$id"], Resource.from_contents(v)) for v in [common, envelope]])
a2ui = Draft202012Validator(envelope, registry=registry)
studio = Draft202012Validator(schema)
prompt = (root / "protocol/适配Prompt.txt").read_text(encoding="utf8")
examples = [("prompt", json.loads(prompt[prompt.index('{\n  "version"'):]))]
examples.extend((p.name,read(p)) for p in list((root/"protocol/samples").glob("*.adapter.json")) + [Path(p) for p in sys.argv[2:]])
for name, profile in examples:
    studio.validate(profile)
    a2ui.validate(profile["ui"])
    print("v2 and A2UI 1.0 validated:", name)

