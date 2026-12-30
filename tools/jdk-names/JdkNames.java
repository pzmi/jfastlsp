// The names of the JDK's small types (PROJ-04, plan §5.8) and of all types that a package has (PROJ-02): reads the API of
// each release as `javac --release` sees it and writes one table, for each type the union over the releases of its supertypes
// and of its members' names, and for each package that of its public types' names. Names and type relations only: no
// signature, no code, no documentation. Run by `just jdk-names`.
//
// Usage: java JdkNames.java write RULES TABLE    the whole table; needs a JDK that knows every release of the rules
//        java JdkNames.java check RULES TABLE    what this JDK can say of the table: all of it, byte for byte, when it
//                                                knows every release, else all that concerns the releases it knows
//        java JdkNames.java test                 the hand cases
//
// RULES, `KEY VALUE` lines, says which types the table holds:
//   releases FIRST LAST     packages PREFIX (dotted)
//   through KIND MOST       the types of those packages and of the kind (`interface`) with at most MOST member names, inherited ones counted,
//                           that gained none since the release that brought them (FIRST for the older ones)
//   also NAME               a type held for its names alone (binary name with `/`)
//
// TABLE, sorted, tab-separated, `#` lines aside:
//   MARK SINCE NAME SUPERTYPES METHODS FIELDS TYPES
// MARK is `+` for a type that the rule takes, `.` for one that is only above such a type or named by `also`. A list's
// items are parted by commas; one that came after the type did has `@RELEASE`. A `#-` line is a type that the rule took
// when it came and a later release put out: the release, and the first of the names it gained then, or `(kind)` where it
// is no longer an open type of the kind.
//
// Behind the types comes a line for each package that a release exports:
//   = SINCE PACKAGE NAMES
// the names of all its public types at the top of a file, in whichever release: a name that is not there no release has.

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.TreeSet;
import java.util.stream.Collectors;
import java.util.zip.ZipFile;
import javax.lang.model.SourceVersion;
import javax.lang.model.element.Element;
import javax.lang.model.element.ElementKind;
import javax.lang.model.element.Modifier;
import javax.lang.model.element.ModuleElement;
import javax.lang.model.element.TypeElement;
import javax.lang.model.type.DeclaredType;
import javax.lang.model.type.TypeKind;
import javax.lang.model.type.TypeMirror;
import javax.lang.model.util.ElementFilter;
import javax.lang.model.util.Elements;
import javax.tools.ToolProvider;

public final class JdkNames {
  private JdkNames() {}

  /** What the table says of a type: supertypes, methods, fields, member types. */
  private static final int LISTS = 4;

  /** A type of one release. `open`: a class outside its package may name it. */
  record Type(String kind, boolean open, List<Set<String>> lists) {}

  /** A type over all releases: when it came, and when each item did. */
  record Whole(int since, List<TreeMap<String, Integer>> lists) {}

  record Rules(int first, int last, String packages, String kind, int most, Set<String> also) {}

  record Table(TreeMap<String, String> lines, TreeMap<String, String> out, TreeMap<String, String> packages) {
    Table() {
      this(new TreeMap<>(), new TreeMap<>(), new TreeMap<>());
    }
  }

  public static void main(String[] args) throws Exception {
    if (args.length == 1 && args[0].equals("test")) {
      Cases.run();
      return;
    }
    if (args.length != 3 || !Set.of("write", "check").contains(args[0])) {
      System.err.println("usage: JdkNames write|check RULES TABLE, or JdkNames test");
      System.exit(2);
    }
    Rules rules = rules(Files.readAllLines(Path.of(args[1])));
    int known = Math.min(rules.last, SourceVersion.latest().ordinal());
    TreeMap<Integer, Map<String, Type>> releases = new TreeMap<>();
    for (int release = rules.first; release <= known; release++) {
      releases.put(release, read(release, rules.packages));
    }
    Table made = table(releases, rules);
    Path at = Path.of(args[2]);
    if (args[0].equals("write")) {
      if (known < rules.last) {
        throw new IllegalStateException("this JDK knows releases to " + known + ", the rules ask for " + rules.last);
      }
      Files.writeString(at, text(made, rules));
      return;
    }
    List<String> differs =
        known == rules.last
            ? differences(text(made, rules).lines().toList(), Files.readAllLines(at))
            : differences(made, parse(Files.readAllLines(at)), known);
    if (!Files.readAllLines(at).contains(head(rules))) {
      differs = List.of("the table is not of the releases that the rules name");
    }
    differs.forEach(System.err::println);
    if (!differs.isEmpty()) {
      System.err.println(at + " is not what the rules make of the JDK's releases " + rules.first + " to " + known
          + ": `just jdk-names write table` makes it");
      System.exit(1);
    }
    System.out.println(at + ": as the JDK has it, releases " + rules.first + " to " + known + " of " + rules.last);
  }

  static Rules rules(List<String> lines) {
    Map<String, String> one = new TreeMap<>();
    Set<String> also = new TreeSet<>();
    for (String line : lines) {
      if (line.isBlank() || line.startsWith("#")) {
        continue;
      }
      String[] parts = line.split(" ", 2);
      if (parts[0].equals("also")) {
        also.add(parts[1]);
      } else if (!Set.of("releases", "packages", "through").contains(parts[0]) || one.put(parts[0], parts[1]) != null) {
        throw new IllegalArgumentException("not a rule, or a second one: " + line);
      }
    }
    String[] releases = one.get("releases").split(" ");
    String[] through = one.get("through").split(" ");
    return new Rules(Integer.parseInt(releases[0]), Integer.parseInt(releases[1]), one.get("packages"),
        through[0], Integer.parseInt(through[1]), also);
  }

  // What one release has.

  /** The types of the packages, and all above them, by binary name. */
  static Map<String, Type> read(int release, String packages) throws IOException {
    var javac = (com.sun.source.util.JavacTask) ToolProvider.getSystemJavaCompiler()
        .getTask(null, null, d -> {}, List.of("--release", "" + release, "-proc:none"), List.of("java.lang.Object"), null);
    Elements elements = javac.getElements();
    // Until a type is asked for, JDK 21 has not found its modules.
    elements.getTypeElement("java.lang.Object");
    Map<String, Type> types = new TreeMap<>();
    for (String name : packages(elements, release, packages)) {
      for (TypeElement type : ElementFilter.typesIn(elements.getPackageElement(name).getEnclosedElements())) {
        add(elements, type, false, types);
      }
    }
    if (!types.containsKey("java/lang/Object") || types.size() < 1000) {
      throw new IllegalStateException("release " + release + " was not read: " + types.size() + " types");
    }
    return types;
  }

  private static Set<String> packages(Elements elements, int release, String prefix) throws IOException {
    Set<String> names = new TreeSet<>();
    if (release > 8) {
      for (ModuleElement module : elements.getAllModuleElements()) {
        for (var exports : ElementFilter.exportsIn(module.getDirectives())) {
          if (exports.getTargetModules() == null) {
            names.add(exports.getPackage().getQualifiedName().toString());
          }
        }
      }
    } else {
      // Release 8 has no modules to ask: its packages are those of the entries that `ct.sym` has for it.
      try (ZipFile symbols = new ZipFile(Path.of(System.getProperty("java.home"), "lib", "ct.sym").toFile())) {
        symbols.stream().map(entry -> entry.getName().split("/")).filter(at -> at[0].contains("8")).forEach(at -> {
          int java = List.of(at).indexOf("java");
          if (java > 0 && at[at.length - 1].endsWith(".sig")) {
            names.add(String.join(".", List.of(at).subList(java, at.length - 1)));
          }
        });
      }
    }
    names.removeIf(name -> !name.equals(prefix) && !name.startsWith(prefix + "."));
    names.removeIf(name -> elements.getPackageElement(name) == null);
    return names;
  }

  /**
   * Adds the type, what is above it and the types in it. One that no class outside its package may name comes only when it
   * is `above` another.
   */
  private static void add(Elements elements, TypeElement type, boolean above, Map<String, Type> types) {
    boolean named = true;
    for (Element at = type; at instanceof TypeElement; at = at.getEnclosingElement()) {
      named &= open(at);
    }
    String name = binary(elements, type);
    if (types.containsKey(name) || !named && !above) {
      return;
    }
    List<Set<String>> lists = new ArrayList<>();
    for (int i = 0; i < LISTS; i++) {
      lists.add(new TreeSet<>());
    }
    types.put(name, new Type(type.getKind().isInterface() ? "interface" : "class", named, lists));
    List<TypeMirror> supertypes = new ArrayList<>(type.getInterfaces());
    if (type.getSuperclass().getKind() != TypeKind.NONE) {
      supertypes.add(type.getSuperclass());
    }
    for (TypeMirror one : supertypes) {
      if (one.getKind() != TypeKind.DECLARED) {
        throw new IllegalStateException(name + " is below something that is not there: " + one);
      }
      TypeElement up = (TypeElement) ((DeclaredType) one).asElement();
      lists.get(0).add(binary(elements, up));
      add(elements, up, true, types);
    }
    for (Element member : type.getEnclosedElements()) {
      if (!open(member)) {
        continue;
      }
      String called = member.getSimpleName().toString();
      ElementKind kind = member.getKind();
      if (kind == ElementKind.METHOD) {
        // A static method of an interface is no member of what is below it (JLS 8.4.8, 9.4.1).
        if (!(type.getKind().isInterface() && member.getModifiers().contains(Modifier.STATIC))) {
          lists.get(1).add(called);
        }
      } else if (kind.isField()) {
        lists.get(2).add(called);
      } else if (member instanceof TypeElement inner) {
        lists.get(3).add(called);
        add(elements, inner, false, types);
      }
    }
  }

  private static boolean open(Element element) {
    Set<Modifier> has = element.getModifiers();
    return has.contains(Modifier.PUBLIC) || has.contains(Modifier.PROTECTED);
  }

  private static String binary(Elements elements, TypeElement type) {
    return elements.getBinaryName(type).toString().replace('.', '/');
  }

  // What the rules make of the releases.

  static Table table(TreeMap<Integer, Map<String, Type>> releases, Rules rules) {
    TreeMap<String, Whole> all = new TreeMap<>();
    releases.forEach((release, types) -> types.forEach((name, type) -> {
      Whole whole = all.computeIfAbsent(name, n -> new Whole(release, new ArrayList<>()));
      for (int i = 0; i < LISTS; i++) {
        if (whole.lists.size() == i) {
          whole.lists.add(new TreeMap<>());
        }
        for (String item : type.lists.get(i)) {
          whole.lists.get(i).putIfAbsent(item, release);
        }
      }
    }));
    Table made = new Table();
    packages(releases, rules).forEach((name, whole) -> made.packages.put(name,
        "=\t" + whole.since + "\t" + name + "\t" + items(whole.lists.get(0), whole.since)));
    Set<String> through = new TreeSet<>();
    all.forEach((name, whole) -> {
      // A type of other packages is held only where it is above one of these: a JAR may have it too.
      if (!name.startsWith(rules.packages.replace('.', '/') + "/") || !fits(releases.get(whole.since).get(name), rules)) {
        return;
      }
      Set<String> then = members(name, releases.get(whole.since));
      if (then.size() > rules.most) {
        return;
      }
      for (var release : releases.tailMap(whole.since).entrySet()) {
        Type type = release.getValue().get(name);
        if (type != null && !fits(type, rules)) {
          made.out.put(name, release.getKey() + "\t(kind)");
          return;
        }
        Set<String> gained = members(name, release.getValue());
        gained.removeAll(then);
        if (!gained.isEmpty()) {
          made.out.put(name, release.getKey() + "\t" + gained.iterator().next());
          return;
        }
      }
      through.add(name);
    });
    Set<String> held = new TreeSet<>();
    List<String> next = new ArrayList<>(through);
    for (String name : rules.also) {
      if (!all.containsKey(name)) {
        throw new IllegalStateException("no release has " + name);
      }
      next.add(name);
    }
    while (!next.isEmpty()) {
      String name = next.remove(next.size() - 1);
      if (held.add(name)) {
        next.addAll(all.get(name).lists.get(0).keySet());
      }
    }
    for (String name : held) {
      made.lines.put(name, line(name, all.get(name), through.contains(name)));
    }
    return made;
  }

  /** The packages of the rules, each with the types that another package may name. */
  private static TreeMap<String, Whole> packages(TreeMap<Integer, Map<String, Type>> releases, Rules rules) {
    TreeMap<String, Whole> packages = new TreeMap<>();
    releases.forEach((release, types) -> types.forEach((name, type) -> {
      if (type.open && name.indexOf('$') < 0 && name.startsWith(rules.packages.replace('.', '/') + "/")) {
        int end = name.lastIndexOf('/');
        packages.computeIfAbsent(name.substring(0, end), n -> new Whole(release, List.of(new TreeMap<>())))
            .lists.get(0).putIfAbsent(name.substring(end + 1), release);
      }
    }));
    return packages;
  }

  private static boolean fits(Type type, Rules rules) {
    return type.open && type.kind.equals(rules.kind);
  }

  /** The names of a type's members in one release, those from above included; none where the release has no such type. */
  private static Set<String> members(String name, Map<String, Type> types) {
    Set<String> names = new TreeSet<>();
    Set<String> seen = new HashSet<>();
    List<String> next = new ArrayList<>(List.of(name));
    while (!next.isEmpty()) {
      String at = next.remove(next.size() - 1);
      Type type = types.get(at);
      if (type != null && seen.add(at)) {
        type.lists.subList(1, LISTS).forEach(names::addAll);
        next.addAll(type.lists.get(0));
      }
    }
    return names;
  }

  private static String line(String name, Whole whole, boolean through) {
    return (through ? "+" : ".") + "\t" + whole.since + "\t" + name + "\t"
        + whole.lists.stream()
            .map(list -> items(list, whole.since))
            .collect(Collectors.joining("\t"));
  }

  private static String items(Map<String, Integer> list, int since) {
    return list.entrySet().stream()
        .map(item -> item.getKey() + (item.getValue() > since ? "@" + item.getValue() : ""))
        .collect(Collectors.joining(","));
  }

  static String text(Table made, Rules rules) {
    StringBuilder text = new StringBuilder();
    text.append("# Names and type relations of OpenJDK's API, releases ").append(rules.first).append(" to ").append(rules.last)
        .append(", read from JDK ").append(Runtime.version()).append(".\n")
        .append("# Made by tools/jdk-names (`just jdk-names write table`), never by hand; NOTICE beside it says where it comes from.\n")
        .append(head(rules)).append('\n');
    made.lines.values().forEach(line -> text.append(line).append('\n'));
    made.packages.values().forEach(line -> text.append(line).append('\n'));
    made.out.forEach((name, why) -> text.append("#-\t").append(name).append('\t').append(why).append('\n'));
    return text.toString();
  }

  private static String head(Rules rules) {
    return "releases\t" + rules.first + "\t" + rules.last;
  }

  // What a JDK that is older than the table can say of it.

  static Table parse(List<String> lines) {
    Table table = new Table();
    for (String line : lines) {
      String[] parts = line.split("\t", -1);
      if (parts[0].equals("#-")) {
        table.out.put(parts[1], parts[2] + "\t" + parts[3]);
      } else if (parts[0].equals("=")) {
        table.packages.put(parts[2], line);
      } else if (!line.startsWith("#") && !parts[0].equals("releases")) {
        table.lines.put(parts[2], line);
      }
    }
    return table;
  }

  /** The table as it was made when `last` was the last release. */
  static Table upTo(Table whole, int last) {
    Table then = new Table();
    upTo(whole.lines, then.lines, last);
    upTo(whole.packages, then.packages, last);
    whole.out.forEach((name, why) -> {
      if (Integer.parseInt(why.split("\t")[0]) <= last) {
        then.out.put(name, why);
      }
    });
    return then;
  }

  private static void upTo(Map<String, String> whole, Map<String, String> then, int last) {
    whole.forEach((name, line) -> {
      String[] parts = line.split("\t", -1);
      if (Integer.parseInt(parts[1]) > last) {
        return;
      }
      for (int i = 3; i < parts.length; i++) {
        parts[i] = List.of(parts[i].split(",")).stream()
            .filter(item -> item.indexOf('@') < 0 || Integer.parseInt(item.substring(item.indexOf('@') + 1)) <= last)
            .collect(Collectors.joining(","));
      }
      then.put(name, String.join("\t", parts));
    });
  }

  /** What the releases to `last` make, against what the table of more releases says of them. */
  static List<String> differences(Table made, Table whole, int last) {
    Table then = upTo(whole, last);
    // What only a later release took out of the table, and what is above such a type alone.
    Set<String> left = new TreeSet<>();
    List<String> next = new ArrayList<>(whole.out.keySet());
    next.removeAll(then.out.keySet());
    while (!next.isEmpty()) {
      String name = next.remove(next.size() - 1);
      String line = made.lines.get(name);
      if (line != null && !then.lines.containsKey(name) && left.add(name)) {
        next.addAll(List.of(line.split("\t", -1)[3].split(",")));
      }
    }
    TreeMap<String, String> of = new TreeMap<>(made.lines);
    of.keySet().removeAll(left);
    List<String> differs = differences(List.copyOf(of.values()), List.copyOf(then.lines.values()));
    differs.addAll(differences(List.copyOf(made.packages.values()), List.copyOf(then.packages.values())));
    differs.addAll(differences(lines(made.out), lines(then.out)));
    return differs;
  }

  private static List<String> lines(Map<String, String> out) {
    return out.entrySet().stream().map(e -> "#-\t" + e.getKey() + "\t" + e.getValue()).toList();
  }

  static List<String> differences(List<String> made, List<String> has) {
    List<String> differs = new ArrayList<>();
    has.stream().filter(line -> !made.contains(line)).forEach(line -> differs.add("table: " + line));
    made.stream().filter(line -> !has.contains(line)).forEach(line -> differs.add("  JDK: " + line));
    if (differs.isEmpty() && !made.equals(has)) {
      differs.add("the same lines in another order");
    }
    return differs;
  }

  /** Hand cases: the rules on releases written here, then what is read of this JDK. */
  private static final class Cases {
    private static int failed;

    static void run() throws IOException {
      rulesOnSmallReleases();
      checksOfAnOlderJdk();
      theJdkItself();
      if (failed > 0) {
        System.exit(1);
      }
      System.out.println("jdk-names: every case holds");
    }

    private static void same(String what, Object expected, Object got) {
      if (!expected.equals(got)) {
        failed++;
        System.err.println(what + "\n  expected " + expected + "\n  got      " + got);
      }
    }

    private static final Rules RULES = new Rules(8, 10, "a", "interface", 2, Set.of("a/Root"));

    /** `kind supertypes methods fields types`, each list parted by commas or `-`; a kind with `*` is not open. */
    private static Type type(String text) {
      String[] parts = text.split(" ");
      List<Set<String>> lists = new ArrayList<>();
      for (int i = 1; i <= LISTS; i++) {
        lists.add(parts[i].equals("-") ? Set.of() : new TreeSet<>(List.of(parts[i].split(","))));
      }
      return new Type(parts[0].replace("*", ""), !parts[0].endsWith("*"), lists);
    }

    private static TreeMap<Integer, Map<String, Type>> releases(int last) {
      TreeMap<Integer, Map<String, Type>> releases = new TreeMap<>();
      for (int release = 8; release <= last; release++) {
        Map<String, Type> types = new TreeMap<>();
        types.put("a/Root", type("class - r" + (release > 9 ? ",late" : "") + " - -"));
        types.put("a/Same", type("interface a/Up m - -"));
        types.put("a/Up", type("interface* - u - -"));
        types.put("a/Three", type("interface - m,n o -"));
        types.put("a/Class", type("class a/Root m - -"));
        types.put("a/Inherits", type("interface a/Three - - -"));
        types.put("a/GrowsIn9", type("interface - m" + (release > 8 ? ",z" : "") + " - -"));
        types.put("a/GrowsIn10", type("interface a/AboveIt m - " + (release > 9 ? "T" : "-")));
        types.put("a/AboveIt", type("interface* - - - -"));
        types.put("a/Turns", type((release > 9 ? "class" : "interface") + " - m - -"));
        if (release == 9) {
          types.put("a/OnlyIn9", type("interface - m - -"));
        }
        if (release == 10) {
          types.put("a/New", type("interface - m f -"));
        }
        // The union: a name that one release alone has stays.
        types.put("a/Loses", type("interface - " + (release == 8 ? "m,gone" : "m") + " - -"));
        types.put("a/Parent", type("interface " + (release > 9 ? "a/Same" : "-") + " m,u - -"));
        types.put("ax/Other", type("interface - m - -"));
        types.put("a/Outer$Inner", type("class - m - -"));
        if (release == 9) {
          types.put("a/b/Of", type("class - - - -"));
        }
        types.put("a/BelowOther", type("interface ax/Other - - -"));
        releases.put(release, types);
      }
      return releases;
    }

    private static void rulesOnSmallReleases() {
      Table made = table(releases(10), RULES);
      same("the table", List.of(
          "+\t10\ta/New\t\tm\tf\t",
          "+\t8\ta/BelowOther\tax/Other\t\t\t",
          "+\t8\ta/Loses\t\tgone,m\t\t",
          "+\t8\ta/Parent\ta/Same@10\tm,u\t\t",
          "+\t8\ta/Same\ta/Up\tm\t\t",
          "+\t9\ta/OnlyIn9\t\tm\t\t",
          ".\t8\ta/Root\t\tlate@10,r\t\t",
          ".\t8\ta/Up\t\tu\t\t",
          ".\t8\tax/Other\t\tm\t\t"), made.lines.values().stream().sorted().toList());
      same("the packages", List.of(
          "=\t8\ta\tBelowOther,Class,GrowsIn10,GrowsIn9,Inherits,Loses,New@10,OnlyIn9@9,Parent,Root,Same,Three,Turns",
          "=\t9\ta/b\tOf"), List.copyOf(made.packages.values()));
      same("what fell out", Map.of("a/GrowsIn9", "9\tz", "a/GrowsIn10", "10\tT", "a/Turns", "10\t(kind)"), made.out);
    }

    private static void checksOfAnOlderJdk() {
      Table whole = parse(text(table(releases(10), RULES), RULES).lines().toList());
      Table older = table(releases(9), RULES);
      same("an older JDK agrees", List.of(), differences(older, whole, 9));
      // Each a change of a table by hand that concerns release 8 or 9.
      Map<String, String> plants = Map.of(
          "a/Same", "+\t8\ta/Same\ta/Up\t\t\t",
          "a/Up", ".\t8\ta/Up\t\tu,x\t\t",
          "a/OnlyIn9", "+\t10\ta/OnlyIn9\t\tm\t\t",
          "a/Root", ".\t8\ta/Root\t\tlate@9,r\t\t",
          "a/Three", "+\t8\ta/Three\t\tm,n\to\t");
      plants.forEach((name, line) -> {
        Table altered = new Table(new TreeMap<>(whole.lines), whole.out, whole.packages);
        altered.lines.put(name, line);
        same("a planted " + name + " is found", false, differences(older, altered, 9).isEmpty());
      });
      for (String name : List.of("a/Same", "a/Loses", "a/OnlyIn9")) {
        Table altered = new Table(new TreeMap<>(whole.lines), whole.out, whole.packages);
        altered.lines.remove(name);
        same("a removed " + name + " is found", false, differences(older, altered, 9).isEmpty());
      }
      for (String name : whole.out.keySet()) {
        Table altered = new Table(whole.lines, new TreeMap<>(whole.out), whole.packages);
        altered.out.remove(name);
        same("that " + name + " fell out is not left unsaid", false, differences(older, altered, 9).isEmpty());
      }
      Map<String, String> packages = Map.of(
          "a", whole.packages.get("a").replace("Class,", ""), "a/b", "=\t9\ta/b\tOf,Plant", "a/c", "=\t8\ta/c\tNo");
      packages.forEach((name, line) -> {
        Table altered = new Table(whole.lines, whole.out, new TreeMap<>(whole.packages));
        altered.packages.put(name, line);
        same("a planted package " + name + " is found", false, differences(older, altered, 9).isEmpty());
      });
      // What it cannot see: a change that only release 10 can speak of.
      Table altered = new Table(new TreeMap<>(whole.lines), whole.out, whole.packages);
      altered.lines.remove("a/New");
      same("release 10 is not an older JDK's to judge", List.of(), differences(older, altered, 9));
    }

    private static void theJdkItself() throws IOException {
      Map<String, Type> eight = read(8, "java");
      Map<String, Type> then = read(11, "java");
      Map<String, Type> own = read(21, "java");
      // What another package may name, and no more: `java.lang` has types that only it sees.
      String lang = table(new TreeMap<>(Map.of(8, eight, 21, own)), new Rules(8, 21, "java", "interface", 3, Set.of()))
          .packages.get("java/lang");
      Set<String> names = Set.of(lang.split("\t")[3].split(","));
      same("the types of a package", List.of(true, true, true, false, false, false),
          List.of(names.contains("String"), names.contains("Compiler"), names.contains("Record@21"),
              names.contains("AbstractStringBuilder"), names.contains("Entry"), names.contains("Shutdown")));
      same("a member of one release", List.of(true, false),
          List.of(eight.get("java/lang/Thread").lists.get(1).contains("destroy"),
              then.get("java/lang/Thread").lists.get(1).contains("destroy")));
      same("a type of one release", List.of(true, false),
          List.of(eight.containsKey("java/util/jar/Pack200$Packer"), own.containsKey("java/util/jar/Pack200$Packer")));
      for (Map<String, Type> release : List.of(eight, then, own)) {
        Type parent = release.get("java/util/concurrent/atomic/Striped64");
        same("a parent that is not public", List.of(false, true),
            List.of(parent.open, release.get("java/util/concurrent/atomic/LongAdder").lists.get(0)
                .contains("java/util/concurrent/atomic/Striped64")));
        same("nothing that only its package sees", false, parent.lists.get(1).contains("longAccumulate"));
        same("a static method of an interface", List.of(false, true),
            List.of(release.get("java/util/Comparator").lists.get(1).contains("naturalOrder"),
                release.get("java/util/Comparator").lists.get(1).contains("compare")));
        same("a static method of a class", true, release.get("java/lang/Enum").lists.get(1).contains("valueOf"));
        same("a type that is above another first", true, release.get("java/io/Closeable").open);
        same("a type in a type", Set.of("Entry"), release.get("java/util/Map").lists.get(3));
      }
    }
  }
}
