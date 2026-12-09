"""Throwaway pass 2: cards -> Section, dl.facts -> Facts, badges -> Badge."""
import re
import sys


def add_import(s, line):
    if line in s:
        return s
    lines = s.split('\n')
    last = max(i for i, l in enumerate(lines) if l.startswith('import ') or l.startswith("} from '"))
    return '\n'.join(lines[: last + 1] + [line] + lines[last + 1 :])


def sections(s):
    used = False
    # <section|form className="card[ danger-zone]" [other attrs]>\n  <Heading level={N}[ id="x"]>Title</Heading>
    pat = re.compile(
        r'<(?P<tag>section|form)(?P<pre>[^>]*?) className="card(?P<danger> danger-zone)?"(?P<post>[^>]*)>\n'
        r'(?P<indent>[ ]*)<Heading level=\{(?P<level>[23])\}(?: id="[^"]*")?>(?P<title>[^<\n]*)</Heading>\n'
    )
    while True:
        m = pat.search(s)
        if not m:
            break
        tag = m.group('tag')
        attrs = (m.group('pre') + m.group('post'))
        attrs = re.sub(r'\s*aria-labelledby="[^"]*"', '', attrs)
        props = [f'title="{m.group("title")}"']
        if m.group('level') == '3':
            props.append('level={3}')
        if m.group('danger'):
            props.append('tone="danger"')
        if tag == 'form':
            props.insert(0, 'as="form"')
        opening = '<Section ' + ' '.join(props) + attrs + '>\n'
        # matching close: next </tag> at the same indentation as the opening
        line_start = s.rfind('\n', 0, m.start()) + 1
        indent = s[line_start:m.start()]
        close_tok = f'\n{indent}</{tag}>'
        close = s.find(close_tok, m.end())
        if close < 0:
            raise SystemExit(f'no close for {m.group(0)!r}')
        s = s[: m.start()] + opening + s[m.end() : close] + f'\n{indent}</Section>' + s[close + len(close_tok) :]
        used = True
    if used:
        s = add_import(s, "import { Section } from '@/components/Section'")
    return s


def facts(s):
    if '<dl className="facts">' not in s:
        return s

    def fact(m):
        label, value = m.group('label'), m.group('value')
        lab = f'"{label}"' if '<' not in label and '{' not in label else '{<>' + label + '</>}'
        return f'<Fact label={lab}>{value}</Fact>'

    s = re.sub(r'<dt>(?P<label>.*?)</dt>(?P<ws>\s*)<dd>(?P<value>.*?)</dd>', lambda m: fact(m), s, flags=re.S)
    s = s.replace('<dl className="facts">', '<Facts>').replace('</dl>', '</Facts>')
    return add_import(s, "import { Fact, Facts } from '@/components/Facts'")


def badges(s):
    pat = re.compile(r'<span className="badge(?: badge-(?P<tone>accent|danger))?">(?P<body>.*?)</span>')
    if not pat.search(s):
        return s
    s = pat.sub(lambda m: (f'<Badge tone="{m.group("tone")}">' if m.group('tone') else '<Badge>') + m.group('body') + '</Badge>', s)
    return add_import(s, "import { Badge } from '@/components/Badge'")


for path in sys.argv[1:]:
    src = open(path).read()
    out = badges(facts(sections(src)))
    if out != src:
        open(path, 'w').write(out)
        print(path)
