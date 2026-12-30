#!/usr/bin/env bash
# Print the packages that Gradle's own API brings to a class path, for `SPACES` (those with `.*`)
# and `BUNDLED` in crates/jfl-application/src/gradle_api.rs (PREC-26): one a line, those of every version together.
# A build of a plugin compiles with gradleApi(), gradleTestKit() and localGroovy(), whether it writes so or a
# plugin of Gradle's does. What they bring is in the distribution, in no cache of dependencies, and the largest
# JAR of it Gradle makes itself. So a build that is made here is asked for its class path.
#
#   bash scripts/gradle-packages.sh
#
# Name spaces that belong to the JARs' owners are printed once, by their first segments (SPACES below); of the
# rest, what is bundled, each package. Needs the pinned JDK (mise) and `unzip`; the archives come from
# scripts/gradle-fetch.sh. Gradle runs offline, in a home of its own that is deleted after.
set -euo pipefail

VERSIONS=(8.14.3 9.9.1)
SPACES='org/gradle groovy org/codehaus/groovy org/apache/groovy groovyjarjarantlr groovyjarjarantlr4 groovyjarjarasm groovyjarjarpicocli kotlin org/apache/tools/ant com/github/javaparser net/rubygrapefruit'

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT
JAVA_HOME="$(mise where java)"
export JAVA_HOME GRADLE_USER_HOME="$scratch/home"

mkdir "$scratch/build"
echo "rootProject.name = 'api'" > "$scratch/build/settings.gradle"
cat > "$scratch/build/build.gradle" <<'GRADLE'
plugins { id 'java' }
dependencies { implementation gradleApi(); implementation gradleTestKit(); implementation localGroovy() }
tasks.register('jars') {
  def jars = configurations.compileClasspath
  doLast { jars.files.each { println "jar $it" } }
}
GRADLE

for version in "${VERSIONS[@]}"; do
  zip="$(bash "$here/gradle-fetch.sh" "$version")"
  unzip -q "$zip" -d "$scratch"
  (cd "$scratch/build" && "$scratch/gradle-$version/bin/gradle" --offline --no-daemon --quiet jars) \
    | sed -n 's/^jar //p' > "$scratch/jars"
  [ -s "$scratch/jars" ] || { echo "gradle-packages: Gradle $version named no JAR" >&2; exit 1; }
  while IFS= read -r jar; do unzip -Z1 "$jar" '*.class'; done < "$scratch/jars" >> "$scratch/classes"
done

sed -E 's|^META-INF/versions/[0-9]+/||' "$scratch/classes" | { grep '/' || true; } | sed 's|/[^/]*$||' | LC_ALL=C sort -u \
  | awk -v spaces="$SPACES" '
      BEGIN { n = split(spaces, space, " ") }
      { for (i = 1; i <= n; i++) if (index($0 "/", space[i] "/") == 1) { seen[i] = 1; next } print }
      END { for (i = 1; i <= n; i++) if (seen[i]) print space[i] "/*"; else print "gradle-packages: no class in " space[i] > "/dev/stderr" }' \
  | tr / . | LC_ALL=C sort
