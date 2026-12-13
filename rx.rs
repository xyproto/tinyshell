#[derive(Debug, Clone)]
enum Item {
    Ch(char),
    Range(char, char),
    Class(String),
    Digit(bool),
    Word(bool),
    Space(bool),
}

#[derive(Debug, Clone)]
enum Node {
    Char(char),
    Any,
    Set(Vec<Item>, bool),
    Start,
    End,
    WordB(bool),
    Group(Box<Node>, Option<usize>),
    Alt(Vec<Node>),
    Cat(Vec<Node>),
    Rep(Box<Node>, usize, usize, bool),
    Back(usize),
}

pub struct Regex {
    node: Node,
    pub groups: usize,
    icase: bool,
}

struct P<'a> {
    s: &'a [char],
    i: usize,
    groups: usize,
}

impl P<'_> {
    fn alt(&mut self) -> Result<Node, String> {
        let mut alts = vec![self.cat()?];
        while self.s.get(self.i) == Some(&'|') {
            self.i += 1;
            alts.push(self.cat()?);
        }
        Ok(if alts.len() == 1 { alts.pop().unwrap() } else { Node::Alt(alts) })
    }

    fn cat(&mut self) -> Result<Node, String> {
        let mut items = Vec::new();
        while let Some(&c) = self.s.get(self.i) {
            if c == '|' || c == ')' {
                break;
            }
            let atom = self.atom()?;
            let atom = self.quant(atom)?;
            items.push(atom);
        }
        Ok(Node::Cat(items))
    }

    fn num(&mut self) -> Option<usize> {
        let start = self.i;
        while self.s.get(self.i).is_some_and(|c| c.is_ascii_digit()) {
            self.i += 1;
        }
        if start == self.i {
            return None;
        }
        self.s[start..self.i].iter().collect::<String>().parse().ok()
    }

    fn quant(&mut self, atom: Node) -> Result<Node, String> {
        let (min, max) = match self.s.get(self.i) {
            Some('*') => (0, usize::MAX),
            Some('+') => (1, usize::MAX),
            Some('?') => (0, 1),
            Some('{') => {
                let save = self.i;
                self.i += 1;
                let Some(lo) = self.num() else {
                    self.i = save;
                    return Ok(atom);
                };
                let hi = if self.s.get(self.i) == Some(&',') {
                    self.i += 1;
                    self.num().unwrap_or(usize::MAX)
                } else {
                    lo
                };
                if self.s.get(self.i) != Some(&'}') {
                    self.i = save;
                    return Ok(atom);
                }
                (lo, hi)
            }
            _ => return Ok(atom),
        };
        self.i += 1;
        let mut greedy = true;
        if self.s.get(self.i) == Some(&'?') {
            greedy = false;
            self.i += 1;
        } else if self.s.get(self.i) == Some(&'+') {
            self.i += 1;
        }
        Ok(Node::Rep(Box::new(atom), min, max, greedy))
    }

    fn escape_item(&mut self, c: char) -> Item {
        match c {
            'd' => Item::Digit(true),
            'D' => Item::Digit(false),
            'w' => Item::Word(true),
            'W' => Item::Word(false),
            's' => Item::Space(true),
            'S' => Item::Space(false),
            'n' => Item::Ch('\n'),
            't' => Item::Ch('\t'),
            'r' => Item::Ch('\r'),
            c => Item::Ch(c),
        }
    }

    fn atom(&mut self) -> Result<Node, String> {
        let c = self.s[self.i];
        self.i += 1;
        Ok(match c {
            '.' => Node::Any,
            '^' => Node::Start,
            '$' => Node::End,
            '(' => {
                let mut cap = true;
                if self.s.get(self.i) == Some(&'?') && self.s.get(self.i + 1) == Some(&':') {
                    self.i += 2;
                    cap = false;
                }
                let n = if cap {
                    self.groups += 1;
                    Some(self.groups)
                } else {
                    None
                };
                let inner = self.alt()?;
                if self.s.get(self.i) != Some(&')') {
                    return Err("missing ) in regex".into());
                }
                self.i += 1;
                Node::Group(Box::new(inner), n)
            }
            '[' => self.set()?,
            '\\' => {
                let Some(&e) = self.s.get(self.i) else { return Err("trailing \\ in regex".into()) };
                self.i += 1;
                match e {
                    'b' => Node::WordB(true),
                    'B' => Node::WordB(false),
                    'A' => Node::Start,
                    'z' | 'Z' => Node::End,
                    '1'..='9' => Node::Back(e.to_digit(10).unwrap() as usize),
                    _ => match self.escape_item(e) {
                        Item::Ch(c) => Node::Char(c),
                        item => Node::Set(vec![item], false),
                    },
                }
            }
            c => Node::Char(c),
        })
    }

    fn set(&mut self) -> Result<Node, String> {
        let mut neg = false;
        if self.s.get(self.i) == Some(&'^') {
            neg = true;
            self.i += 1;
        }
        let mut items = Vec::new();
        let mut first = true;
        loop {
            let Some(&c) = self.s.get(self.i) else { return Err("missing ] in regex".into()) };
            if c == ']' && !first {
                self.i += 1;
                break;
            }
            first = false;
            self.i += 1;
            let lo = if c == '[' && self.s.get(self.i) == Some(&':') {
                let rest: String = self.s[self.i + 1..].iter().collect();
                if let Some(end) = rest.find(":]") {
                    let name = rest[..end].to_string();
                    self.i += 1 + end + 2;
                    items.push(Item::Class(name));
                    continue;
                }
                Item::Ch('[')
            } else if c == '\\' {
                let e = self.s.get(self.i).copied().unwrap_or('\\');
                self.i += 1;
                self.escape_item(e)
            } else {
                Item::Ch(c)
            };
            if let Item::Ch(l) = lo
                && self.s.get(self.i) == Some(&'-')
                && self.s.get(self.i + 1).is_some_and(|&c| c != ']')
            {
                let mut h = self.s[self.i + 1];
                self.i += 2;
                if h == '\\' {
                    h = self.s.get(self.i).copied().unwrap_or('\\');
                    self.i += 1;
                }
                items.push(Item::Range(l, h));
                continue;
            }
            items.push(lo);
        }
        Ok(Node::Set(items, neg))
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn plain_width(n: &Node) -> Option<usize> {
    match n {
        Node::Char(_) | Node::Any | Node::Set(..) => Some(1),
        Node::Cat(items) => {
            let mut w = 0;
            for it in items {
                w += plain_width(it)?;
            }
            Some(w)
        }
        Node::Group(inner, None) => plain_width(inner),
        Node::Alt(alts) => {
            let w = plain_width(alts.first()?)?;
            alts[1..].iter().all(|a| plain_width(a) == Some(w)).then_some(w)
        }
        _ => None,
    }
}

const MAX_STEPS: usize = 20_000_000;
const MAX_DEPTH: usize = 4096;

impl Item {
    fn matches(&self, c: char, icase: bool) -> bool {
        match self {
            Item::Ch(x) => *x == c || (icase && x.to_lowercase().eq(c.to_lowercase())),
            Item::Range(a, b) => {
                (*a <= c && c <= *b)
                    || (icase && {
                        let l = c.to_ascii_lowercase();
                        let u = c.to_ascii_uppercase();
                        (*a <= l && l <= *b) || (*a <= u && u <= *b)
                    })
            }
            Item::Class(n) => crate::glob::posix_class(n, c),
            Item::Digit(p) => c.is_ascii_digit() == *p,
            Item::Word(p) => is_word(c) == *p,
            Item::Space(p) => c.is_whitespace() == *p,
        }
    }
}

pub type Caps = Vec<Option<(usize, usize)>>;

struct M<'a> {
    t: &'a [char],
    icase: bool,
    steps: usize,
    depth: usize,
    gave_up: bool,
}

impl M<'_> {
    fn eq(&self, a: char, b: char) -> bool {
        a == b || (self.icase && a.to_lowercase().eq(b.to_lowercase()))
    }

    fn step(&self, n: &Node, i: usize) -> Option<usize> {
        if i >= self.t.len() {
            return None;
        }
        let c = self.t[i];
        let ok = match n {
            Node::Char(x) => self.eq(c, *x),
            Node::Any => c != '\n',
            Node::Set(items, neg) => items.iter().any(|it| it.matches(c, self.icase)) != *neg,
            _ => return None,
        };
        ok.then_some(i + 1)
    }

    fn match_plain(&self, n: &Node, i: usize) -> Option<usize> {
        match n {
            Node::Char(_) | Node::Any | Node::Set(..) => self.step(n, i),
            Node::Cat(items) => {
                let mut j = i;
                for it in items {
                    j = self.match_plain(it, j)?;
                }
                Some(j)
            }
            Node::Group(inner, None) => self.match_plain(inner, i),
            Node::Alt(alts) => alts.iter().find_map(|a| self.match_plain(a, i)),
            _ => None,
        }
    }

    fn tick(&mut self) -> bool {
        self.steps += 1;
        if self.steps > MAX_STEPS {
            self.gave_up = true;
        }
        !self.gave_up
    }

    fn m(&mut self, n: &Node, i: usize, caps: &mut Caps, k: &mut dyn FnMut(&mut Self, usize, &mut Caps) -> bool) -> bool {
        if self.depth >= MAX_DEPTH {
            self.gave_up = true;
        }
        if self.gave_up {
            return false;
        }
        self.depth += 1;
        let r = self.m_inner(n, i, caps, k);
        self.depth -= 1;
        r
    }

    fn m_inner(&mut self, n: &Node, i: usize, caps: &mut Caps, k: &mut dyn FnMut(&mut Self, usize, &mut Caps) -> bool) -> bool {
        if !self.tick() {
            return false;
        }
        match n {
            Node::Char(c) => i < self.t.len() && self.eq(self.t[i], *c) && k(self, i + 1, caps),
            Node::Any => i < self.t.len() && self.t[i] != '\n' && k(self, i + 1, caps),
            Node::Set(items, neg) => i < self.t.len() && items.iter().any(|it| it.matches(self.t[i], self.icase)) != *neg && k(self, i + 1, caps),
            Node::Start => i == 0 && k(self, i, caps),
            Node::End => i == self.t.len() && k(self, i, caps),
            Node::WordB(want) => {
                let a = i > 0 && is_word(self.t[i - 1]);
                let b = i < self.t.len() && is_word(self.t[i]);
                ((a != b) == *want) && k(self, i, caps)
            }
            Node::Back(g) => {
                let Some(Some((s, e))) = caps.get(*g).copied() else { return k(self, i, caps) };
                let len = e - s;
                if i + len > self.t.len() {
                    return false;
                }
                for x in 0..len {
                    if !self.eq(self.t[s + x], self.t[i + x]) {
                        return false;
                    }
                }
                k(self, i + len, caps)
            }
            Node::Group(inner, g) => match g {
                None => self.m(inner, i, caps, k),
                Some(g) => {
                    let g = *g;
                    let old = caps[g];
                    let ok = self.m(inner, i, caps, &mut |me: &mut Self, j, caps: &mut Caps| {
                        let prev = caps[g];
                        caps[g] = Some((i, j));
                        if k(me, j, caps) {
                            return true;
                        }
                        caps[g] = prev;
                        false
                    });
                    if !ok {
                        caps[g] = old;
                    }
                    ok
                }
            },
            Node::Alt(alts) => alts.iter().any(|a| self.m(a, i, caps, k)),
            Node::Cat(items) => self.cat(items, 0, i, caps, k),
            Node::Rep(inner, min, max, greedy) => self.rep(inner, *min, *max, *greedy, 0, i, usize::MAX, caps, k),
        }
    }

    fn cat(&mut self, items: &[Node], n: usize, i: usize, caps: &mut Caps, k: &mut dyn FnMut(&mut Self, usize, &mut Caps) -> bool) -> bool {
        if n == items.len() {
            return k(self, i, caps);
        }
        self.m(&items[n], i, caps, &mut |me: &mut Self, j, caps: &mut Caps| me.cat(items, n + 1, j, caps, k))
    }

    #[allow(clippy::too_many_arguments)]
    fn rep_char(&mut self, inner: &Node, min: usize, max: usize, greedy: bool, i: usize, caps: &mut Caps, k: &mut dyn FnMut(&mut Self, usize, &mut Caps) -> bool) -> bool {
        if greedy {
            let mut j = i;
            let mut count = 0;
            while count < max {
                if !self.tick() {
                    return false;
                }
                let Some(nj) = self.step(inner, j) else { break };
                j = nj;
                count += 1;
            }
            loop {
                if count >= min && k(self, j, caps) {
                    return true;
                }
                if count <= min {
                    return false;
                }
                j -= 1;
                count -= 1;
            }
        }
        let mut j = i;
        let mut count = 0;
        loop {
            if count >= min && k(self, j, caps) {
                return true;
            }
            if count >= max || !self.tick() {
                return false;
            }
            let Some(nj) = self.step(inner, j) else { return false };
            j = nj;
            count += 1;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn rep_group(&mut self, inner: &Node, g: Option<usize>, w: usize, min: usize, max: usize, greedy: bool, i: usize, caps: &mut Caps, k: &mut dyn FnMut(&mut Self, usize, &mut Caps) -> bool) -> bool {
        let old = g.map(|g| caps[g]);
        let setcap = |caps: &mut Caps, j: usize, count: usize| {
            if let Some(g) = g {
                caps[g] = if count == 0 { old.unwrap_or(None) } else { Some((j - w, j)) };
            }
        };
        if greedy {
            let mut j = i;
            let mut count = 0;
            while count < max {
                if !self.tick() {
                    return false;
                }
                let Some(nj) = self.match_plain(inner, j) else { break };
                j = nj;
                count += 1;
            }
            loop {
                setcap(caps, j, count);
                if count >= min && k(self, j, caps) {
                    return true;
                }
                if count <= min {
                    break;
                }
                j -= w;
                count -= 1;
            }
        } else {
            let mut j = i;
            let mut count = 0;
            loop {
                setcap(caps, j, count);
                if count >= min && k(self, j, caps) {
                    return true;
                }
                if count >= max || !self.tick() {
                    break;
                }
                let Some(nj) = self.match_plain(inner, j) else { break };
                j = nj;
                count += 1;
            }
        }
        setcap(caps, i, 0);
        false
    }

    #[allow(clippy::too_many_arguments)]
    fn rep(&mut self, inner: &Node, min: usize, max: usize, greedy: bool, count: usize, i: usize, last: usize, caps: &mut Caps, k: &mut dyn FnMut(&mut Self, usize, &mut Caps) -> bool) -> bool {
        if count == 0 {
            if matches!(inner, Node::Char(_) | Node::Any | Node::Set(..)) {
                return self.rep_char(inner, min, max, greedy, i, caps, k);
            }
            if let Node::Group(body, g) = inner
                && let Some(w) = plain_width(body)
                && w > 0
            {
                return self.rep_group(body, *g, w, min, max, greedy, i, caps, k);
            }
        }
        if count >= min && !greedy && k(self, i, caps) {
            return true;
        }
        if count < max && (count < min || i != last) {
            let more = self.m(inner, i, caps, &mut |me: &mut Self, j, caps: &mut Caps| {
                if j == i && count >= min {
                    return false;
                }
                me.rep(inner, min, max, greedy, count + 1, j, i, caps, k)
            });
            if more {
                return true;
            }
        }
        count >= min && greedy && k(self, i, caps)
    }
}

impl Regex {
    pub fn new(pat: &str, icase: bool) -> Result<Regex, String> {
        let s: Vec<char> = pat.chars().collect();
        let mut p = P { s: &s, i: 0, groups: 0 };
        let node = p.alt()?;
        if p.i < s.len() {
            return Err(format!("unmatched ) in regex {pat}"));
        }
        Ok(Regex { node, groups: p.groups, icase })
    }

    pub fn find_at(&self, t: &[char], start: usize) -> Result<Option<Caps>, String> {
        let anchored = matches!(&self.node, Node::Cat(v) if matches!(v.first(), Some(Node::Start)));
        let mut m = M { t, icase: self.icase, steps: 0, depth: 0, gave_up: false };
        for i in start..=t.len() {
            let found = self.match_here(&mut m, i);
            if m.gave_up {
                return Err("the regex needs too much backtracking for this text".into());
            }
            if found.is_some() {
                return Ok(found);
            }
            if anchored {
                break;
            }
        }
        Ok(None)
    }

    fn match_here(&self, m: &mut M, i: usize) -> Option<Caps> {
        let mut caps: Caps = vec![None; self.groups + 1];
        let mut end = None;
        let ok = m.m(&self.node, i, &mut caps, &mut |_, j, _| {
            end = Some(j);
            true
        });
        if ok {
            caps[0] = Some((i, end.unwrap()));
            Some(caps)
        } else {
            None
        }
    }
}

pub fn expand_replacement(rep: &str, t: &[char], caps: &Caps) -> String {
    let r: Vec<char> = rep.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    let group = |n: usize, out: &mut String| {
        if let Some(Some((s, e))) = caps.get(n) {
            out.extend(&t[*s..*e]);
        }
    };
    while i < r.len() {
        let c = r[i];
        if (c == '$' || c == '\\') && i + 1 < r.len() {
            let d = r[i + 1];
            if d.is_ascii_digit() {
                let mut j = i + 1;
                let mut n = 0;
                while j < r.len() && r[j].is_ascii_digit() && j < i + 3 {
                    n = n * 10 + r[j].to_digit(10).unwrap() as usize;
                    j += 1;
                }
                group(n, &mut out);
                i = j;
                continue;
            }
            if c == '$'
                && d == '{'
                && let Some(end) = r[i + 2..].iter().position(|&x| x == '}')
            {
                let n: String = r[i + 2..i + 2 + end].iter().collect();
                if let Ok(n) = n.parse::<usize>() {
                    group(n, &mut out);
                    i += 3 + end;
                    continue;
                }
            }
            if d == c {
                out.push(c);
                i += 2;
                continue;
            }
            if c == '\\' {
                match d {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    _ => {
                        out.push(d);
                    }
                }
                i += 2;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}
