//! What a file that is not indexed says of a tool that changes the classes of the view while they are compiled (PREC-22). A
//! proof takes for granted that a class has the members and the supertypes that its file writes; a compiler plugin can add to
//! both, and so can an aspect. Lombok is known apart, by what each of its annotations does.
//!
//! Two kinds, told apart by what they reach:
//! - **a plugin of javac** (`-Xplugin:Name`), which may change every class, the JDK's too: [`ToolSigns::plugin`];
//! - **AspectJ**, which changes the classes that it compiles, and only where some declaration adds to one:
//!   [`ToolSigns::compiles_aspects`] and [`ToolSigns::adds_to_classes`].
//!
//! **What is not known says yes,** in a file that has the sign's word: a plugin whose name is a variable, an aspect whose braces do
//! not close. A comment says nothing.
//!
//! **Known limits:** the words are sought in Gradle's scripts, in build logic written in Kotlin or Groovy, in `pom.xml` and in
//! the file by which javac finds a plugin. One that is turned on from Java, from a version catalog, by the settings of a
//! machine or by a convention plugin outside the view is not seen, nor is a processor that reaches into javac as Lombok does.
//!
//! An aspect in AspectJ's own syntax in a `.java` file is not told apart from any other syntax error: where that compiler is
//! on, each such file counts as one that adds to a class ([`crate::resolver::ClassChange::Aspect`]).
//!
//! That AspectJ adds what [`adds_to_classes`] looks for is its programming guide's word: no compiler of it was asked.

use core::ops::Range;
use std::borrow::Cow;

use crate::groovy_comments;
use crate::kotlin_comments;
use crate::languages::Reading;

/// The file by which javac finds the plugins on its path, in a directory `META-INF/services`.
pub const PLUGIN_SERVICE: &str = "com.sun.source.util.Plugin";

/// Maven's build file.
pub const MAVEN_BUILD: &str = "pom.xml";

/// The plugins of javac that are known to leave a class as it is written: Error Prone reports, and changes no tree that is
/// compiled. An allowlist: any other name refuses.
const HARMLESS_PLUGINS: [&str; 1] = ["ErrorProne"];

/// What one file says of tools that change classes. Of a build's file the first two are asked, and of an aspect's the last.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ToolSigns {
    /// A plugin of javac may be on that may change a class.
    pub plugin: bool,
    /// The project may be compiled with AspectJ.
    pub compiles_aspects: bool,
    /// The file may add a member or a supertype to a class in another file.
    pub adds_to_classes: bool,
    /// The build file may be other projects' parent, wherever they are.
    pub is_parent: bool,
}

impl ToolSigns {
    /// Of a file that is not read.
    pub const UNKNOWN: Self = Self {
        plugin: true,
        compiles_aspects: true,
        adds_to_classes: true,
        is_parent: true,
    };
}

/// What a file of `reading` says whose content is `bytes`, in whatever encoding: a build file's words are ASCII, and Maven takes
/// a `pom.xml` in the encoding that it names. One whose words may not stand there byte by byte (UTF-16, EBCDIC) is not known,
/// nor is an aspect that is not UTF-8, whose names count.
///
/// Pinned by: `class_tools::tests::should_read_the_signs_of_a_build_file_when_it_is_not_utf8`.
#[must_use]
pub fn signs(reading: Reading, bytes: &[u8]) -> ToolSigns {
    let text = String::from_utf8_lossy(bytes);
    let foreign = matches!(text, Cow::Owned(_));
    let wide = (foreign || reading == Reading::Maven) && bytes.contains(&0);
    // Not even its own element: the encoding is not one that has ASCII in it.
    let strange = foreign && reading == Reading::Maven && !text.contains("<project");
    if wide || strange || (foreign && reading == Reading::AspectJ) {
        return ToolSigns::UNKNOWN;
    }
    signs_of(reading, &text)
}

/// What `text`, a file of `reading`, says.
///
/// Pinned by: `class_tools::tests::should_see_a_plugin_when_it_is_not_known_to_be_harmless` and
/// `::should_see_the_compiler_of_aspects_only_when_the_build_turns_it_on`.
fn signs_of(reading: Reading, text: &str) -> ToolSigns {
    let mut signs = ToolSigns::default();
    let comments = match reading {
        Reading::AspectJ => {
            signs.adds_to_classes = adds_to_classes(text);
            return signs;
        }
        Reading::PluginService => {
            signs.plugin = true;
            return signs;
        }
        Reading::Maven => xml_comments(text),
        // Nearly every script and source: its comments are not looked for.
        Reading::Groovy | Reading::Kotlin if !may_sign(text) => return signs,
        Reading::Groovy => groovy_comments::comments(text),
        Reading::Kotlin => kotlin_comments::comments(text).unwrap_or_default(),
        _ => return signs,
    };
    let code = Code {
        text,
        comments: &comments,
    };
    signs.plugin = code.places("Xplugin").any(|at| code.may_be_a_plugin(at))
        || code.places("systems.manifold").next().is_some();
    signs.compiles_aspects = code.compiles_aspects();
    signs.is_parent =
        reading == Reading::Maven && code.places("<packaging>pom</packaging>").next().is_some();
    signs
}

/// Whether `text` holds any of the words that a sign of a script is told by.
fn may_sign(text: &str) -> bool {
    let words = ["Xplugin", "systems.manifold", "ajc"];
    words.iter().any(|word| text.contains(word))
        || text
            .as_bytes()
            .windows(ASPECTJ.len())
            .any(|at| at.eq_ignore_ascii_case(ASPECTJ.as_bytes()))
}

/// The comments of an XML file, in order. One without its end is none.
fn xml_comments(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut at = 0_usize;
    while let Some((before, rest)) = text
        .get(at..)
        .and_then(|rest| rest.split_once("<!--"))
        .and_then(|(before, rest)| Some((before.len(), rest.find("-->")?)))
    {
        let start = at.saturating_add(before);
        at = start.saturating_add(rest).saturating_add("<!---->".len());
        found.push(start..at);
    }
    found
}

/// A build file's text and where its comments are.
struct Code<'t> {
    text: &'t str,
    comments: &'t [Range<usize>],
}

impl<'t> Code<'t> {
    fn in_a_comment(&self, at: usize) -> bool {
        let next = self.comments.partition_point(|comment| comment.end <= at);
        let comment = self.comments.get(next);
        comment.is_some_and(|comment| comment.contains(&at))
    }

    /// Where `word` is outside a comment, each place at its end.
    fn places(&self, word: &'static str) -> impl Iterator<Item = usize> + '_ {
        self.text
            .match_indices(word)
            .filter(|(at, _)| !self.in_a_comment(*at))
            .map(|(at, word)| at.saturating_add(word.len()))
    }

    /// Whether what stands behind an `Xplugin` that ends at `at` may name a plugin that changes a class. `-Xplugin=` is
    /// Kotlin's compiler's.
    fn may_be_a_plugin(&self, at: usize) -> bool {
        let behind = self.text.get(at..).unwrap_or("");
        if behind.starts_with('=') {
            return false;
        }
        let known = behind.strip_prefix(':').is_some_and(|named| {
            let end = named.find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '<'));
            let name = named.get(..end.unwrap_or(named.len()));
            name.is_some_and(|name| HARMLESS_PLUGINS.contains(&name))
        });
        !known
    }

    /// Whether the build may turn AspectJ's compiler on: by a word that names a plugin of the build with `aspectj` in it, or
    /// by the compiler's own name. A library of AspectJ's is none, nor is a plugin that is only made known (`apply false`).
    fn compiles_aspects(&self) -> bool {
        let part = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '-' | '_');
        let mut at = 0_usize;
        self.text.split(|c| !part(c)).any(|word| {
            let start = at;
            // The separator is one character.
            at = start.saturating_add(word.len());
            let after = self.text.get(at..).unwrap_or("");
            at = at.saturating_add(after.chars().next().map_or(0, char::len_utf8));
            let before = self.text.get(..start).unwrap_or("");
            turns_aspects_on(word)
                && !is_only_known(after)
                && !is_a_version(before, after)
                && !self.in_a_comment(start)
        })
    }
}

/// What the names of AspectJ's plugins have in them, in any case of letters.
const ASPECTJ: &str = "aspectj";

/// How far behind a plugin's name its `apply false` is looked for: a version stands between, and no line is read whole for
/// each word on it.
const FAR: usize = 256;

/// Whether the plugin before `after` is made known to a build and not turned on.
fn is_only_known(after: &str) -> bool {
    let near = after.get(..after.floor_char_boundary(FAR)).unwrap_or("");
    let statement = near.split(['\n', '\r', ';']).next().unwrap_or("");
    statement.contains("apply false") || statement.contains("apply(false)")
}

/// Whether the word between `before` and `after` is a variable that holds a version: it is given a number (`aspectj = "1.9"`),
/// or stands last in a library's coordinates (`"org.aspectj:aspectjweaver:$aspectj"`).
fn is_a_version(before: &str, after: &str) -> bool {
    let given = after.trim_start_matches([' ', '\t']);
    let given = given.strip_prefix(['=', ':']).and_then(|value| {
        let value = value.trim_start_matches([' ', '\t']);
        value.strip_prefix(['"', '\''])
    });
    let number = given.is_some_and(|value| value.starts_with(|c: char| c.is_ascii_digit()));
    number || before.ends_with(":$") || before.ends_with(":${")
}

/// Whether `word` of a build file may be AspectJ's compiler or a plugin that runs it.
fn turns_aspects_on(word: &str) -> bool {
    if word.split('.').any(|part| matches!(part, "ajc" | "iajc")) {
        return true;
    }
    let word = word.to_ascii_lowercase();
    if !word.contains(ASPECTJ) {
        return false;
    }
    let library = [
        "aspectjrt",
        "aspectjweaver",
        "aspectjtools",
        "aspectjmatcher",
    ]
    .iter()
    .any(|library| word.split(['.', ':', '-']).any(|part| part == *library));
    let coordinates = word.trim_start_matches(':').contains(':');
    let catalog = word.starts_with("libs.") && !word.starts_with("libs.plugins.");
    let group = word == "org.aspectj";
    let version = word.contains("version");
    let starter = word.ends_with("-starter-aspectj");
    !(library || coordinates || catalog || group || version || starter)
}

/// A piece of a text in Java or AspectJ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Token<'t> {
    Word(&'t str),
    /// A string's or a character's.
    Text,
    Mark(char),
}

/// Whether the AspectJ file `text` may add to a class that is not its own: by a `declare parents`, by a member that is
/// declared with another type before its name (`void Account.close() {}`), or by an annotation that does it. Advice, a pointcut
/// and the other `declare`s add nothing that a name can mean. A text that is not read to its end does.
///
/// Pinned by: `class_tools::tests::should_see_what_an_aspect_adds_to_a_class_when_it_is_declared`.
fn adds_to_classes(text: &str) -> bool {
    let Some(tokens) = tokens(text) else {
        return true;
    };
    // How many of the open braces are of types, whose members are declarations; and of what else is open inside.
    let mut types = 0_usize;
    let mut inside = 0_usize;
    // A field's value, up to its `;`.
    let mut value = false;
    let mut round = 0_usize;
    let mut header: Vec<Token<'_>> = Vec::new();
    for token in tokens {
        if matches!(token, Token::Word("DeclareParents" | "DeclareMixin")) {
            return true;
        }
        match token {
            Token::Mark('(') => round = round.saturating_add(1),
            Token::Mark(')') => {
                let Some(less) = round.checked_sub(1) else {
                    return true;
                };
                round = less;
            }
            _ => {}
        }
        if inside > 0 {
            match token {
                Token::Mark('{') => inside = inside.saturating_add(1),
                Token::Mark('}') => inside = inside.saturating_sub(1),
                _ => {}
            }
            continue;
        }
        let open = round > 0;
        match token {
            // In an annotation's arguments, or in a value.
            Token::Mark('{') if open || value => inside = 1,
            Token::Mark('}') if open || value => return true,
            Token::Mark(';') if !open => {
                if !value && adds(&header) {
                    return true;
                }
                header.clear();
                value = false;
            }
            _ if value => {}
            Token::Mark('=') if !open => {
                if adds(&header) {
                    return true;
                }
                header.clear();
                value = true;
            }
            Token::Mark('{') => {
                if is_a_type(&header) {
                    types = types.saturating_add(1);
                } else if adds(&header) {
                    return true;
                } else {
                    inside = 1;
                }
                header.clear();
            }
            Token::Mark('}') => {
                let Some(less) = types.checked_sub(1) else {
                    return true;
                };
                types = less;
                header.clear();
            }
            _ => header.push(token),
        }
    }
    types > 0 || inside > 0 || round > 0 || value
}

/// Whether `header`, what stands before a `{`, is a type's.
fn is_a_type(header: &[Token<'_>]) -> bool {
    let mut round = 0_usize;
    let mut before = None;
    header.iter().any(|&token| {
        match token {
            Token::Mark('(') => round = round.saturating_add(1),
            Token::Mark(')') => round = round.saturating_sub(1),
            _ => {}
        }
        let word = matches!(
            token,
            Token::Word("class" | "interface" | "enum" | "record" | "aspect")
        );
        let is = word && round == 0 && before != Some(Token::Mark('.'));
        before = Some(token);
        is
    })
}

/// Whether `header`, what stands before a member's body, value or `;`, adds to another type.
fn adds(header: &[Token<'_>]) -> bool {
    if let Some(at) = header.iter().position(|t| *t == Token::Word("declare")) {
        return header.get(at.saturating_add(1)) == Some(&Token::Word("parents"));
    }
    if matches!(
        header.first(),
        Some(Token::Word("package" | "import")) | None
    ) {
        return false;
    }
    let mut at = 0_usize;
    let mut angle = 0_usize;
    let token = |at: usize| header.get(at).copied();
    while let Some(here) = token(at) {
        let next = at.saturating_add(1);
        match here {
            Token::Mark('@') => {
                at = behind_an_annotation(header, next);
                continue;
            }
            Token::Mark('<') => angle = angle.saturating_add(1),
            Token::Mark('>') => angle = angle.saturating_sub(1),
            // What follows is a parameter, a pointcut or a `throws`.
            Token::Mark('(') if angle == 0 => return false,
            Token::Word("pointcut") => return false,
            Token::Mark('.') if angle == 0 => {
                let named = matches!(token(next), Some(Token::Word(_)));
                let mut end = next.saturating_add(1);
                // `int Account.sizes[];`, and not `a.B[] all();`
                while token(end) == Some(Token::Mark('[')) {
                    end = end.saturating_add(2);
                }
                let ends = matches!(token(end), None | Some(Token::Mark('(' | ',')));
                if named && ends {
                    return true;
                }
            }
            _ => {}
        }
        at = next;
    }
    false
}

/// Where the annotation of `header` ends whose name starts at `at`.
fn behind_an_annotation(header: &[Token<'_>], mut at: usize) -> usize {
    while matches!(header.get(at), Some(Token::Word(_))) {
        at = at.saturating_add(1);
        if header.get(at) != Some(&Token::Mark('.')) {
            break;
        }
        at = at.saturating_add(1);
    }
    if header.get(at) != Some(&Token::Mark('(')) {
        return at;
    }
    let mut round = 0_usize;
    while let Some(token) = header.get(at) {
        at = at.saturating_add(1);
        match token {
            Token::Mark('(') => round = round.saturating_add(1),
            Token::Mark(')') => round = round.saturating_sub(1),
            _ => {}
        }
        if round == 0 {
            break;
        }
    }
    at
}

/// The words and marks of `text`, comments and white space left out; `None` where a comment or a string has no end, or an
/// escape may be any of them.
pub(crate) fn tokens(text: &str) -> Option<Vec<Token<'_>>> {
    if text.contains("\\u") {
        return None;
    }
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let named = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
        let length = if first.is_whitespace() {
            first.len_utf8()
        } else if rest.starts_with("//") {
            rest.find(['\n', '\r']).unwrap_or(rest.len())
        } else if let Some(inner) = rest.strip_prefix("/*") {
            inner.find("*/")?.saturating_add(4)
        } else if let Some(inner) = rest.strip_prefix("\"\"\"") {
            found.push(Token::Text);
            closed(inner, "\"\"\"")?.saturating_add(3)
        } else if matches!(first, '"' | '\'') {
            found.push(Token::Text);
            let quote = if first == '"' { "\"" } else { "'" };
            let length = closed(rest.get(1..)?, quote)?.saturating_add(1);
            if rest.get(..length)?.contains('\n') {
                return None;
            }
            length
        } else if named(first) {
            let length = rest.find(|c| !named(c)).unwrap_or(rest.len());
            found.push(Token::Word(rest.get(..length)?));
            length
        } else {
            found.push(Token::Mark(first));
            first.len_utf8()
        };
        rest = rest.get(length..)?;
    }
    Some(found)
}

/// How long the rest `inner` of a string is with the `quote` that ends it.
fn closed(inner: &str, quote: &str) -> Option<usize> {
    let mut at = 0_usize;
    loop {
        let rest = inner.get(at..)?;
        if rest.starts_with(quote) {
            return Some(at.saturating_add(quote.len()));
        }
        let mut chars = rest.chars();
        let first = chars.next()?;
        at = at.saturating_add(first.len_utf8());
        if first == '\\' {
            at = at.saturating_add(chars.next()?.len_utf8());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_see_a_plugin_when_it_is_not_known_to_be_harmless() {
        // given
        let script = |text: &str| signs_of(Reading::Groovy, text).plugin;
        // when
        let named = [
            r#"options.compilerArgs << "-Xplugin:Manifold""#,
            r#"options.compilerArgs += ['-Xplugin:' + name]"#,
            r#"options.compilerArgs << "-Xplugin:$name""#,
            r#"options.compilerArgs << "-Xplugin:ErrorProne$more""#,
            r#"def flag = "-Xplugin""#,
            r#"id "systems.manifold.manifold-gradle-plugin" version "1""#,
            "/* -Xplugin:ErrorProne */ args '-Xplugin:Made'",
        ]
        .map(script);
        let harmless = [
            r#"options.compilerArgs << "-Xplugin:ErrorProne""#,
            r#"options.compilerArgs << "-Xplugin:ErrorProne -Xep:A:OFF""#,
            "// -Xplugin:Manifold\nplugins {}",
            r#"freeCompilerArgs += "-Xplugin=/a.jar""#,
            "",
        ]
        .map(script);
        let kotlin = signs_of(Reading::Kotlin, "args.add(\"-Xplugin:Made\") // x").plugin;
        let maven = [
            "<arg>-Xplugin:Made</arg>",
            "<arg>-Xplugin:ErrorProne</arg>",
            "<!-- <arg>-Xplugin:Made</arg> --><arg/>",
        ]
        .map(|text| signs_of(Reading::Maven, text).plugin);
        // then
        assert_eq!(named, [true; 7]);
        assert_eq!(harmless, [false; 5]);
        assert!(kotlin);
        assert_eq!(maven, [true, false, false]);
        assert!(signs_of(Reading::PluginService, "a.Made\n").plugin);
        assert!(!signs_of(Reading::Scala, "\"-Xplugin:Made\"").plugin);
    }

    #[test]
    fn should_see_the_compiler_of_aspects_only_when_the_build_turns_it_on() {
        // given
        let on = [
            r#"apply plugin: "io.freefair.aspectj""#,
            r#"id 'io.freefair.aspectj.post-compile-weaving' version '8.13.1'"#,
            "alias(libs.plugins.aspectj)",
            "ant.iajc(source: '21')",
            "compileAspectj { sourceCompatibility = '21' }",
            "id 'io.freefair.aspectj' version '8' apply false\napply plugin: 'io.freefair.aspectj'",
            r#"apply plugin: "$aspectj""#,
            "plugins { id('io.freefair.aspectj') version '8'; id('c.d') version '1' apply false }",
        ];
        let off = [
            r#"id 'io.freefair.aspectj' version '8.13.1' apply false"#,
            r#"alias(libs.plugins.aspectj) apply(false)"#,
            r#"optional("org.aspectj:aspectjweaver")"#,
            r#"api("org.aspectj:aspectjtools:1.9.27")"#,
            "implementation group: 'org.aspectj', name: 'aspectjrt'",
            "implementation(libs.aspectj.weaver)",
            "implementation 'org.springframework.boot:spring-boot-starter-aspectj'",
            "ext.aspectjVersion = '1.9'",
            "// id 'io.freefair.aspectj'",
            r#"api "org.aspectj:aspectjweaver:$aspectj""#,
            r#"api "org.aspectj:aspectjweaver:${aspectj}""#,
            "ext.aspectj = '1.9.24'",
            "ext { versions = [aspectj: '1.9'] }",
            "",
        ];
        let seen = |text: &str| signs_of(Reading::Groovy, text).compiles_aspects;
        // when
        let (on, off) = (on.map(seen), off.map(seen));
        let maven = "<artifactId>aspectj-maven-plugin</artifactId>";
        // then
        assert_eq!(on, [true; 8]);
        assert_eq!(off, [false; 14]);
        assert!(signs_of(Reading::Maven, maven).compiles_aspects);
        for library in ["aspectjweaver", "spring-boot-starter-aspectj"] {
            let text = format!("<artifactId>{library}</artifactId>");
            assert!(
                !signs_of(Reading::Maven, &text).compiles_aspects,
                "{library}"
            );
        }
        assert!(!signs_of(Reading::Maven, maven).is_parent);
        assert!(signs_of(Reading::Maven, "<packaging>pom</packaging>").is_parent);
    }

    #[test]
    fn should_read_the_signs_of_a_build_file_when_it_is_not_utf8() {
        // given: a name in ISO-8859-1 before each
        let latin = |text: &str| [b"<project>Caf\xe9 ", text.as_bytes()].concat();
        let wide =
            |text: &str| -> Vec<u8> { text.encode_utf16().flat_map(u16::to_le_bytes).collect() };
        let plugin = "<arg>-Xplugin:Made</arg>";
        let known = |plugin| ToolSigns {
            plugin,
            ..ToolSigns::default()
        };
        // when
        let seen = [
            (Reading::Maven, latin("<packaging>jar</packaging>")),
            (Reading::Maven, latin(plugin)),
            (Reading::Groovy, latin("plugins {}")),
            (Reading::Kotlin, latin("args.add(\"-Xplugin:Made\")")),
            (Reading::Maven, wide(plugin)),
            // `<project>` in EBCDIC
            (
                Reading::Maven,
                b"\x4c\x97\x99\x96\x91\x85\x83\xa3\x6e".to_vec(),
            ),
            (
                Reading::Groovy,
                [b"\xff\xfe".to_vec(), wide(plugin)].concat(),
            ),
            (Reading::AspectJ, latin("aspect X {}")),
        ]
        .map(|(reading, bytes)| signs(reading, &bytes));
        // then
        let unknown = ToolSigns::UNKNOWN;
        let (none, plugin) = (known(false), known(true));
        assert_eq!(
            seen,
            [
                none, plugin, none, plugin, unknown, unknown, unknown, unknown
            ]
        );
    }

    #[test]
    fn should_see_what_an_aspect_adds_to_a_class_when_it_is_declared() {
        // given: in the body of an aspect
        let adding = [
            "declare parents : a.B implements C;",
            "public void Account.close() { }",
            "public a.B a.Account.owner;",
            "private int Account.count = 0;",
            "Account.new(int a) { this(); }",
            "@Deprecated(since = \"1\") <T> List<T> Account<T>.all() { return null; }",
            "int Account.sizes[];",
            "abstract void Account.f() throws a.E;",
            "static class In { void B.f() {} }",
            "@DeclareParents(\"a.*\") C mixed;",
            "@DeclareMixin(\"a.B\") public static C made() { return null; }",
            "void f() { ",
            "String s = \"",
            "/* ",
            "void \\u0041.f() {}",
            "} }",
        ];
        let harmless = [
            "",
            "pointcut all() : execution(* a.B.c(..)) && if (x == 1);",
            "abstract pointcut some(a.B b);",
            "before(a.B b) : all() && this(b) { b.close(); }",
            "Object around() : call(* *.f(..)) { return a.B.f(); }",
            "after() returning(a.B b) : all() { }",
            "declare error : call(* a.B.f()) : \"no\";",
            "declare precedence : a.B, *;",
            "a.B field = a.B.make(new int[] { 1, 2 }, () -> { x(); });",
            "Map<a.B, a.C> held;",
            "@a.B(value = { a.C.class }) a.B f(a.C c) throws a.D, a.E { a.B.f(); }",
            "abstract void f() throws a.D;",
            "a.B[] all() { return null; }",
            "enum E { A, B(1) { void f() {} }; E(int... i) {} }",
            "static { a.B.f(); }",
            "// void B.f() {}\n/* declare parents: A implements B; */ char c = '{';",
            "String s = \"\"\"\n  { declare parents \"\"\";",
        ];
        let seen = |body: &str| {
            let text = format!(
                "package a.b;\nimport static a.B.*;\npublic aspect X pertarget(all()) {{ {body} }}\n"
            );
            signs_of(Reading::AspectJ, &text).adds_to_classes
        };
        // when
        let (added, kept) = (adding.map(seen), harmless.map(seen));
        // then
        assert_eq!(added, [true; 16]);
        assert_eq!(kept, [false; 17]);
    }
}
