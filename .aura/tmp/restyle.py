"""Throwaway: mechanical part of the zauth ZUI restyle. Usage: restyle.py FILE..."""
import re
import sys


def replace_paired(s, open_re, tag, make_open, close_new):
    """Replace each opening tag matching open_re and its next closing </tag>."""
    out = []
    pos = 0
    pat = re.compile(open_re)
    while True:
        m = pat.search(s, pos)
        if not m:
            out.append(s[pos:])
            break
        close = s.find(f'</{tag}>', m.end())
        if close < 0:
            raise SystemExit(f'no closing </{tag}> for {m.group(0)}')
        out.append(s[pos:m.start()])
        out.append(make_open(m))
        out.append(s[m.end():close])
        out.append(close_new)
        pos = close + len(f'</{tag}>')
    return ''.join(out)


def text_open(m, el):
    classes = m.group('cls').split()
    extra = [c for c in classes if c not in ('muted', 'small')]
    attrs = []
    if el != 'p':
        attrs.append(f'as="{el}"')
    if 'muted' in classes:
        attrs.append('variant="muted"')
    if 'small' in classes:
        attrs.append('size="sm"')
    if extra:
        attrs.append(f'className="{" ".join(extra)}"')
    rest = m.group('rest') or ''
    return '<Text ' + ' '.join(attrs) + rest + '>'


def transform(s):
    used = set()

    def note(name, s2, s1):
        if s2 != s1:
            used.add(name)
        return s2

    # Minor headings: <h2 id="x" className="small muted">
    s2 = re.sub(r'<h2 id="([^"]+)" className="(?:small muted|muted small)">', r'<Text as="h2" id="\1" variant="muted" size="sm" weight="medium">', s)
    if s2 != s:
        used.add('Text')
        # close the h2s that were opened as Text
        parts = s2.split('<Text as="h2"')
        for i in range(1, len(parts)):
            parts[i] = parts[i].replace('</h2>', '</Text>', 1)
        s2 = '<Text as="h2"'.join(parts)
    s = s2

    s = note('PageTitle', replace_paired(s, r'<h1>', 'h1', lambda m: '<PageTitle>', '</PageTitle>'), s)
    for el in ('p', 'span', 'div', 'li', 'dd'):
        rx = rf'<{el} className="(?P<cls>[^"]*\b(?:muted|small)\b[^"]*)"(?P<rest>[^>]*)>'
        s = note('Text', replace_paired(s, rx, el, lambda m, el=el: text_open(m, el), '</Text>'), s)
    s = note('Code', s.replace('<code>', '<Code>').replace('</code>', '</Code>'), s)

    def link_open(m):
        cls = m.group('cls').split()
        attrs = []
        if 'btn-secondary' in cls:
            attrs.append('variant="secondary"')
        if 'btn-danger' in cls:
            attrs.append('variant="danger"')
        if 'btn-block' in cls:
            attrs.append('block')
        return '<ButtonLink' + m.group('pre') + (' ' + ' '.join(attrs) if attrs else '') + m.group('post') + '>'

    s = note(
        'ButtonLink',
        replace_paired(s, r'<Link(?P<pre>[^>]*?) className="(?P<cls>btn [^"]*)"(?P<post>[^>]*)>', 'Link', link_open, '</ButtonLink>'),
        s,
    )
    s = note('Heading', replace_paired(s, r'<h([23])(?P<rest>[^>]*)>', 'h2', lambda m: m.group(0), '</h2>') if False else s, s)
    for level in ('2', '3'):
        s = note(
            'Heading',
            replace_paired(s, rf'<h{level}(?P<rest>(?: [^>]*)?)>', f'h{level}', lambda m, level=level: f'<Heading level={{{level}}}{m.group("rest")}>', '</Heading>'),
            s,
        )
    return s, used


IMPORTS = {
    'PageTitle': "import { PageTitle } from '@/components/PageTitle'",
    'ButtonLink': "import { ButtonLink } from '@/components/ButtonLink'",
}
ZUI = ('Code', 'Heading', 'Text')


def add_imports(s, used):
    lines = s.split('\n')
    zui = sorted(u for u in used if u in ZUI)
    new = []
    if zui:
        m = re.search(r"^import \{ ([^}]*) \} from '@cypher-asi/zui'$", s, re.M)
        if m:
            names = sorted(set(n.strip() for n in m.group(1).split(',')) | set(zui))
            s = s.replace(m.group(0), "import { " + ', '.join(names) + " } from '@cypher-asi/zui'")
            lines = s.split('\n')
        else:
            new.append("import { " + ', '.join(zui) + " } from '@cypher-asi/zui'")
    for u in sorted(used):
        if u in IMPORTS and IMPORTS[u] not in s:
            new.append(IMPORTS[u])
    if not new:
        return s
    last = max(i for i, l in enumerate(lines) if l.startswith('import ') or l.startswith("} from '"))
    return '\n'.join(lines[: last + 1] + new + lines[last + 1 :])


for path in sys.argv[1:]:
    src = open(path).read()
    out, used = transform(src)
    out = add_imports(out, used)
    if out != src:
        open(path, 'w').write(out)
        print(path, sorted(used))
