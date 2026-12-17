"""Regenerate notices from Cargo's locked Windows dependency tree without a network connection."""
from pathlib import Path
from collections import defaultdict
import json
import subprocess

target = 'x86_64-pc-windows-msvc'
metadata=json.loads(subprocess.check_output(['cargo','metadata','--format-version','1','--offline','--locked','--filter-platform',target]))
tree=subprocess.check_output(['cargo','tree','-e','normal','--prefix','none','--format','{p}','--locked','--offline','--target',target],encoding='utf-8')
included=set(' '.join(line.split()[:2]) for line in tree.splitlines())
docs=defaultdict(list)
packages=set()
missing=[]
for p in metadata['packages']:
    name=p['name']+' v'+p['version']
    if name not in included or not p['source']:
        continue
    packages.add(name+'  |  '+str(p['license']))
    base=Path(p['manifest_path']).parent
    sources=[]
    if p['license_file']:
        sources.append(Path(p['license_file']))
    for item in base.iterdir():
        if item.name.lower().startswith(('license','licence','notice','copyright','copying')):
            if item.is_file():
                sources.append(item)
            elif item.is_dir():
                sources.extend(i for i in item.iterdir() if i.is_file())
    if not sources and p['source'].startswith('git+https://github.com/zed-industries/gpui'):
        sources=[Path('licenses/gpui.txt')]
    if not sources:
        fallback={'accesskit':'accesskit','accesskit_consumer':'accesskit','accesskit_windows':'accesskit','lyon_geom':'lyon','lyon_path':'lyon','profiling':'profiling','profiling-procmacros':'profiling','taffy':'taffy','seahash':'seahash'}
        if p['name'] in fallback:
            sources=[Path('licenses/upstream')/(fallback[p['name']]+'.txt')]
        else:
            missing.append(name)
    for path in set(sources):
        text=path.read_text(encoding='utf-8-sig').strip()
        if text and name not in docs[text]:
            docs[text].append(name)
Path('licenses/dependencies.txt').write_text('\n'.join(sorted(packages))+'\n',encoding='utf8')
Path('licenses/third-party.txt').write_text('\n\n'.join(' / '.join(sorted(names))+'\n'+'-'*55+'\n\n'+body for body,names in sorted(docs.items(),key=lambda pair: (sorted(pair[1]),pair[0])))+'\n',encoding='utf-8')
print('Locked Windows dependencies:',len(packages),'Unique license texts:',len(docs),'No adjacent standalone license file:',missing)

