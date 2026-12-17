"""Bundle only public application artifacts. Run from the project root after the release build."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import zipfile

root = Path(__file__).resolve().parent
release = Path(os.environ.get('CARGO_TARGET_DIR', root / 'target')) / 'x86_64-pc-windows-msvc' / 'release'
version = (root / 'Cargo.toml').read_text().split('version = "',1)[1].split('"',1)[0]
name = 'MakerSaveStudio-' + version + '-win-x64'
dist = root/'dist'
dist.mkdir(exist_ok=True)
archive = dist / (name + '.zip')
files = {
    'MakerSaveStudio.exe': release / 'maker-save-studio.exe',
    'CheckAdapter.exe': release / 'check-adapter.exe',
    'LICENSE':root/'LICENSE','SECURITY.md':root/'SECURITY.md',
    'THIRD_PARTY.md':root/'THIRD_PARTY.md',
    'licenses/dependencies.txt':root/'licenses/dependencies.txt',
    'licenses/third-party.txt':root/'licenses/third-party.txt',
    'README.md':root/'README.md', 'ADAPTERS.md':root/'ADAPTERS.md',
    '适配Prompt.txt':root/'protocol/适配Prompt.txt',
    'save-studio.schema.json':root/'protocol/save-studio.schema.json',
    'licenses/gpui.txt':root/'licenses/gpui.txt','licenses/lucide.txt':root/'licenses/lucide.txt'
}
for demo in ['orchard','relic']:
    for kind in ['adapter','save']:
        rel = 'samples/'+demo+'.'+kind+'.json'
        files[rel] = root/'protocol'/rel

# Never walk the project or package the contents of a previous installation.
forbidden = [str(root),os.environ.get("USERPROFILE","")]
payload = {}
for rel, src in files.items():
    data = src.read_bytes()
    if rel in ['README.md','ADAPTERS.md']:
        original=data.decode('utf-8')
        guide=original.replace('](protocol/','](').replace('[贡献指南](CONTRIBUTING.md) 和 ','')
        guide='\n'.join(line for line in guide.splitlines() if '](docs/orchard.png)' not in line)+'\n'
        data=guide.encode('utf-8')
    if not data:
        raise RuntimeError("empty file " + rel)
    for token in forbidden:
        if token and any(token.encode(enc) in data for enc in ["utf-8","utf-16-le"]):
            raise RuntimeError("private path or project detected in " + rel)
    if rel.endswith(".exe") and b'vcruntime140.dll' in data.lower():
        raise RuntimeError("missing static CRT in " + rel)
    payload[rel] = data
assert payload['适配Prompt.txt'] in payload['MakerSaveStudio.exe'], 'rebuild the executable after editing the prompt'
with zipfile.ZipFile(archive, 'w', zipfile.ZIP_DEFLATED, compresslevel=9) as z:
    for rel, data in payload.items():
        z.writestr(name + '/' + rel, data)
with zipfile.ZipFile(archive) as z, tempfile.TemporaryDirectory(prefix='studio-check-') as tmp:
    assert z.testzip() is None
    assert set(z.namelist()) == {name+'/'+rel for rel in files}
    z.extractall(tmp)
    extracted=Path(tmp)/name
    for rel,data in payload.items():
        assert (extracted/rel).read_bytes()==data
    for demo in ['orchard','relic']:
        subprocess.run([str(extracted/'CheckAdapter.exe'), 'samples/'+demo+'.adapter.json', 'samples/'+demo+'.save.json'], cwd=extracted,check=True)
    # Exercise both valid and invalid adjacent UUID checks with synthetic app identities.
    workspace = Path(tmp)/'workspace'
    (workspace/'maker/.maker-mcp').mkdir(parents=True)
    (workspace/'source').mkdir()
    (workspace/'source/save-studio.json').write_bytes(payload["samples/orchard.adapter.json"])
    for demo in ['orchard','relic']:
        project=json.loads(payload["samples/"+demo+".adapter.json"])["project_id"]
        (workspace/'maker/.maker-mcp/config.json').write_text(json.dumps({"project_id":project}))
        r=subprocess.run([str(extracted/'CheckAdapter.exe'),'source/save-studio.json'],cwd=workspace,capture_output=True)
        assert r.returncode==(0 if demo=='orchard' else 1),r
    print("offline samples, CRC, project identity and file allowlist passed")
for rel,data in payload.items():
    target = dist/name/rel
    target.parent.mkdir(parents=True,exist_ok=True)
    target.write_bytes(data)
digest=hashlib.sha256(archive.read_bytes()).hexdigest()
(archive.with_suffix('.zip.sha256')).write_text(digest+'  '+archive.name+'\n',encoding='ascii')
print(name, archive.stat().st_size, len(files), digest)

