//! Which packages Gradle's own API brings to a class path (PREC-26). A build of a plugin compiles with `gradleApi()`,
//! `gradleTestKit()` and `localGroovy()`, and those JARs are in the Gradle distribution, in no cache of dependencies; the
//! largest one Gradle makes itself. So no look at the caches sees that they have a class of the view's name, and the build's
//! text need not say that they are used: a plugin adds them too.
//!
//! Taken from Gradle 8.14.3 and 9.9.1 with `bash scripts/gradle-packages.sh`, which prints both lists; for the next version, add
//! it there and run it again. What another version of Gradle bundles and these do not is not known (plan §2.1).

/// The name spaces whose owners' JARs these are: another version's classes are below them too.
const SPACES: [&str; 12] = [
    "com.github.javaparser",
    "groovy",
    "groovyjarjarantlr",
    "groovyjarjarantlr4",
    "groovyjarjarasm",
    "groovyjarjarpicocli",
    "kotlin",
    "net.rubygrapefruit",
    "org.apache.groovy",
    "org.apache.tools.ant",
    "org.codehaus.groovy",
    "org.gradle",
];

/// The packages of the libraries that are bundled with them, each alone.
const BUNDLED: [&str; 46] = [
    "javax.annotation",
    "javax.annotation.concurrent",
    "javax.annotation.meta",
    "javax.inject",
    "javax.xml",
    "javax.xml.datatype",
    "javax.xml.namespace",
    "javax.xml.parsers",
    "javax.xml.stream",
    "javax.xml.stream.events",
    "javax.xml.stream.util",
    "javax.xml.transform",
    "javax.xml.transform.dom",
    "javax.xml.transform.sax",
    "javax.xml.transform.stax",
    "javax.xml.transform.stream",
    "javax.xml.validation",
    "javax.xml.xpath",
    "org.apache.commons.logging",
    "org.apache.commons.logging.impl",
    "org.apache.log4j",
    "org.apache.log4j.helpers",
    "org.apache.log4j.spi",
    "org.apache.log4j.xml",
    "org.jetbrains.annotations",
    "org.jspecify.annotations",
    "org.slf4j",
    "org.slf4j.bridge",
    "org.slf4j.event",
    "org.slf4j.helpers",
    "org.slf4j.impl",
    "org.slf4j.spi",
    "org.w3c.dom",
    "org.w3c.dom.bootstrap",
    "org.w3c.dom.css",
    "org.w3c.dom.events",
    "org.w3c.dom.html",
    "org.w3c.dom.ls",
    "org.w3c.dom.ranges",
    "org.w3c.dom.stylesheets",
    "org.w3c.dom.traversal",
    "org.w3c.dom.views",
    "org.w3c.dom.xpath",
    "org.xml.sax",
    "org.xml.sax.ext",
    "org.xml.sax.helpers",
];

/// Whether Gradle's own API may have a class in `package`.
///
/// Pinned by: `gradle_api::tests::should_know_a_package_of_gradle_s_api_when_it_is_in_a_name_space_or_bundled`.
pub(crate) fn may_have(package: &str) -> bool {
    let is_below = |space: &&str| {
        let rest = package.strip_prefix(*space);
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
    };
    SPACES.iter().any(is_below) || BUNDLED.binary_search(&package).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_know_a_package_of_gradle_s_api_when_it_is_in_a_name_space_or_bundled() {
        // given
        let packages = [
            ("org.gradle", true),
            ("org.gradle.api.of.a.later.version", true),
            ("groovy.lang", true),
            ("org.slf4j", true),
            ("org.gradlex", false),
            ("org.slf4j.of.a.later.version", false),
            ("org", false),
            ("", false),
        ];
        for (package, want) in packages {
            // when
            let known = may_have(package);
            // then
            assert_eq!(known, want, "{package}");
        }
        assert!(BUNDLED.is_sorted() && SPACES.is_sorted());
    }
}
