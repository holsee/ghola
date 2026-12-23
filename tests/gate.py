"""Run from repo root after building. Uses the rustup llvm-tools-preview component."""
from collections import defaultdict
from pathlib import Path
import csv, json, os, subprocess as sp, sys
from tree_sitter import Language, Parser
import tree_sitter_rust, tree_sitter_typescript

out = Path('target')
rust = Parser(Language(tree_sitter_rust.language()))
ts = Parser(Language(tree_sitter_typescript.language_typescript()))
functions = {'function_item','closure_expression','arrow_function','function_expression',
             'function_declaration','method_definition','generator_function','generator_function_declaration'}
branches = {'if_expression','if_statement','for_expression','for_statement','for_in_statement',
            'while_expression','while_statement','do_statement','loop_expression','ternary_expression',
            'catch_clause','switch_case','try_expression','match_arm','optional_chain','&&','||','??'}


def native():
    def cmd(*args):
        return sp.check_output(args,text=True).strip()
    host = cmd('rustc','-vV').split('host: ')[1].splitlines()[0]
    tools = Path(cmd('rustc','--print','sysroot'))/'lib/rustlib'/host/'bin'
    target = os.getenv('CARGO_BUILD_TARGET',host)
    for src, name, flags in [('src/lib.rs','units',['--test']),('src/bin/inference.rs','infer',[])]:
        exe=out/(name+('.exe' if os.name=='nt' else ''))
        sp.check_call(['rustc','--edition=2021','--target',target,'-L','target/runtime','-C','instrument-coverage','--emit=link,obj',src,'-o',exe,*flags])
        for mode,side in ([('gmr',252),('glr',448)] if not flags else [('unit',0)]):
            trace=out/(mode+'.profraw')
            trace.unlink(missing_ok=True)
            sp.run([exe,*([mode] if side else [])],stdout=sp.PIPE,input=bytes(side*side*3),check=True,
                   env=dict(os.environ,LLVM_PROFILE_FILE=str(trace)))
    # Function hashes differ between optimized service and test builds.
    # Export each object with only its own profiles. Merge by source location.
    lines=defaultdict(bool)
    regions=defaultdict(bool)
    for binary,labels in [('units',['unit']),('infer',['gmr','glr']),('covered',['prepare','studio']),('checks',['checks'])]:
        merged=out/(binary+'.profdata')
        traces=[out/(label+'.profraw') for label in labels]
        sp.check_call([tools/'llvm-profdata','merge','-sparse',*traces,'-o',merged])
        args=[tools/'llvm-cov','export',out/(binary+'.o'),'-instr-profile='+str(merged)]
        report=cmd(*args,'-format=lcov')
        for row in report.splitlines():
            if row.startswith('SF:'): file=Path(row[3:]).resolve()
            if row.startswith('DA:'):
                line,count=map(int,row[3:].split(',')[:2])
                lines[file,line]|=count>0
        # Source columns separate nested closures that share their only line.
        for fn in json.loads(cmd(*args))['data'][0]['functions']:
            files=[Path(name).resolve() for name in fn['filenames']]
            for line,col,_,_,count,index,_,kind in fn['regions']:
                if kind==0:regions[files[index],line,col-1]|=count>0
    hits=defaultdict(list)
    for (path,line),hit in lines.items():hits[path].append((line,None,hit))
    for (path,line,col),hit in regions.items():entries[path].append((line,col,hit))
    return hits


def walk(node):
    yield node
    for child in node.children:
        yield from walk(child)


def measure(path,hits):
    parser=ts if path.suffix=='.ts' else rust
    root=parser.parse(path.read_bytes()).root_node
    assert not root.has_error,path
    funcs=[n for n in walk(root) if n.type in functions]
    for node in funcs:
        def decisions(n):
            return int(n.type in branches)+sum(decisions(c) for c in n.children if c.type not in functions)
        def inside(n,line,col):
            if col is None:return n.start_point.row < line <= n.end_point.row+1
            return tuple(n.start_point)<=(line-1,col)<tuple(n.end_point)
        nested=[f for f in funcs if f!=node and node.start_byte<=f.start_byte and f.end_byte<=node.end_byte]
        points=[hit for line,col,hit in hits if inside(node,line,col)
                and not any(inside(f,line,col) for f in nested)]
        if not points and path.resolve() in entries:
            points=[hit for line,col,hit in entries[path.resolve()] if inside(node,line,col)
                    and not any(inside(f,line,col) for f in nested)]
        cc=1+decisions(node)
        coverage=sum(points)/len(points) if points else 0
        name=node.child_by_field_name('name')
        yield [str(path),node.start_point.row+1,node.start_point.column+1,
               name.text.decode() if name else '<anonymous>',cc,len(points),coverage,cc**2*(1-coverage)**3+cc]


entries=defaultdict(list)
hits=native()
from tests.node_hits import collect
collect(hits,os.environ['NODE_V8_COVERAGE'],entries)
sources={}
for test in ['browser','client','test_precision_first','test_precision','test_auto_ui_first','test_auto_ui']:
    for name,data in json.loads((out/(test+'.json')).read_text(encoding='utf8')).items():
        if name in sources:
            assert sources[name]['statementMap']==data['statementMap']
            for key,n in data['f'].items():sources[name]['f'][key]+=n
            for key,n in data['s'].items():sources[name]['s'][key]+=n
        else:sources[name]=data
for name,report in sources.items():
    for index,loc in report['fnMap'].items():
        pos=loc['loc']['start']
        entries[Path(name).resolve()].append((pos['line'],pos['column'],report['f'][index]>0))
    for index,loc in report['statementMap'].items():
        pos=loc['start']
        hits[Path(name).resolve()].append((pos['line'],pos['column'],report['s'][index]>0))
# lite.rs binds functions that only the Windows library exports.
other=None if os.name=='nt' else Path('src/lite.rs')
if other:print('Not measured on this system:',other)
paths=[*Path('src').rglob('*.rs'),*Path('web').glob('*.ts'),*Path('.').glob('*.ts'),*Path('tests').glob('*.ts')]
rows=sorted((r for p in paths if p!=other for r in measure(p,hits[p.resolve()])),key=lambda r:-r[-1])
with (out/'crap.csv').open('w',newline='') as f:
    writer=csv.writer(f)
    writer.writerow(['path','line','column','function','complexity','points','coverage','CRAP'])
    writer.writerows(rows)
for ext in ['rs','ts']:
    group=[r for r in rows if r[0].endswith(ext)]
    print(ext,len(group),'functions, missing points',sum(not r[5] for r in group),'at least 12',sum(r[-1]>=12 for r in group),'max',group[0])
failed=[r for r in rows if r[-1]>=12 or not r[5]]
for r in failed:print('FAILED',*r)
sys.exit(int(bool(failed)))
