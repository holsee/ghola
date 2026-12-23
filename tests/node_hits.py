"""Merge Node V8 block hits with original TypeScript line positions.
Node --experimental-strip-types preserves source positions (unlike transpilation).
"""
from pathlib import Path
from urllib.parse import urlparse
from urllib.request import url2pathname
import json

def collect(hits,folder,entries):
    seen=set()
    for report in sorted(Path(folder).glob('*.json'),key=lambda f:f.stat().st_mtime,reverse=True):
        for script in json.loads(report.read_text(encoding='utf8'))['result']:
            url=urlparse(script['url'])
            if url.scheme!='file' or not url.path.endswith('.ts'):continue
            path=Path(url2pathname(url.path)).resolve()
            if not path.is_relative_to(Path.cwd()) or 'node_modules' in path.parts:continue
            if path in seen:continue
            seen.add(path)
            text=path.read_bytes().decode()
            # Inline arrows often have no line starting in their body.
            # Preserve V8 invocation counts as a fallback for those functions.
            encoded=text.encode('utf-16-le')
            for function in script['functions'][1:]:
                first=function['ranges'][0]
                prefix=encoded[:2*first['startOffset']].decode('utf-16-le')
                line=1+prefix.count('\n')
                column=len(prefix.split('\n')[-1].encode())
                entries[path].append((line,column,first['count']>0))
            ranges=[r for f in script['functions'] for r in f['ranges']]
            offset=0
            for i,line in enumerate(text.splitlines(keepends=True)):
                stripped=line.strip()
                col=len(line)-len(line.lstrip())
                if stripped and not stripped.startswith(('//','import ','}',']',')')):
                    valid=[r for r in ranges if r['startOffset']<=offset+col<r['endOffset']]
                    if valid:
                        inner=min(valid,key=lambda r:r['endOffset']-r['startOffset'])
                        hits[path].append((i+1,col,inner['count']>0))
                offset+=len(line.encode('utf-16-le'))//2
