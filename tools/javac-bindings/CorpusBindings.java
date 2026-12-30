// The javac oracle of `just precision` (PREC-02): attributes many source files of a real repository
// at once with the running JDK's javac, errors and all (its libraries are on the classpath only where they are given), and
// writes where each name binds. Nothing it reads is built, run or kept; the output names places of the
// corpus, so it stays in the build directory and is never committed (doc/bench-corpus.md).
//
// Usage: java <EXPORTS> CorpusBindings.java ROOT OUT [LOMBOK SCRATCH | LIBRARIES] <list, the files relative to ROOT, NUL
// after each. LIBRARIES is a class path that javac reads its libraries from, as data: no processor runs. LOMBOK is Lombok's JAR, whose processor then runs, on the classpath too; SCRATCH a directory for what
// it writes. The files are then read a second time without the processor.
// EXPORTS: --add-exports jdk.compiler/com.sun.tools.javac.{api,code,tree,util}=ALL-UNNAMED. The internal trees
// give each declaration's name position and bind what the public API leaves out in a file with errors.
//
// Output (UTF-8, LF, tab-separated), offsets the bytes of the files as written:
//   decl      ID  KIND  OWNER  NAME  PATH  AT     a declaration: type, constructor, method or field (enum
//                                       constants and record components included), its type's binary name, its name's place
//   use       ID  PATH  AT      a use bound to a declaration above
//   use       ID  PATH  AT  generated   one bound to a constructor that Lombok added: ID is its class, as with a
//                                       default one, and the mark tells the two apart
//   generated KIND  OWNER  NAME  PATH  AT   a use bound to another declaration that Lombok added, or to one inside such
//                                       a type: no file has it, so whoever proves a place there is wrong
//   outside   PATH  AT          one bound to a declaration of the JDK, of a library or of Lombok's JAR: not in the files
//   unbound   PATH  AT          one javac cannot judge: its library is missing, or an argument's is, or two
//                                       modules declare its class
//   local     PATH  AT  KIND    one bound to what is no declaration above: a `variable` (a parameter too), a
//                                       `type-variable` or a `package`. Whoever names a declaration there is wrong
//   component ID  PATH  AT      one bound to the parameter a record's compact constructor takes unwritten: ID is
//                                       the component, the only place it has
//   imports   IDS PATH  AT      the name in a static import of several members, as of overloads: their numbers, a comma between
//   file      PATH              a file read: a name in it without a row is one javac does not look at, with Lombok or
//                                       without
//   overrides ID  ID            the first method overrides or implements the second
//   implements OWNER  NAME  ID   the method NAME that Lombok added to the class OWNER is what a class of the files, that one or
//                                       another, has for the method ID of a type above it
//   without   ID  PATH  AT      a use above that javac binds otherwise where the processor does not run: to ID, or
//                                       with `-` to nothing that the files declare
//   alone     WHY PATH  AT      a use above that javac cannot judge without the processor: an `overload` of what is
//                                       bound above may be meant, or a `type` it needs is unknown
//   moved     ID  PATH  AT      a name that javac has only where the processor does not run, bound as `without` says: Lombok
//                                       took it away, so what the text says there is not what is called
// A default constructor is its class, a record's implicit accessor its component, and an instance of an
// interface with a body the interface: what a reader is sent to. A place is written once, `new T(...)`
// as its constructor. `this`, `super` and `class` are left out, but where they call a constructor.
//
// **A static import's name** javac leaves without a symbol. It is bound here to the static members of that name that the class has or
// inherits and that the file may use (JLS 7.5.3). Where a type above the class is unknown it is not judged: that one may have more.
//
// What Lombok added is what javac holds after the processor ran and the parser had not read: a tree is Lombok's when it
// was not there before. No list of annotations is kept here, and none may be: jfl has one, and this judges it. The
// names inside code that Lombok wrote are no uses. Those of written code that it moved, as a `@Builder.Default` value
// into a method, still are. **A call that it sends elsewhere** (`@ExtensionMethod`, `@Helper`) is still the same call, so its
// written name is bound to what is called now. Any other name that it took away has a `moved` row.
//
// **A proof has to hold whether Lombok runs or not** (plan §2.1: `exact` is bound with evidence, and jfl does not read what
// Lombok writes). So a `without` row says that whoever proves one of the two is wrong: a written member is bound there
// only because Lombok ran, or another would be if it had not. Where javac without the processor cannot judge, because
// a type it needs comes from a generated member, the row is `alone`. It can judge a member selected from a type that it
// knows with all its supertypes, with arguments of known types: when that type has none, the row is `-`.
//
// **When a difference is no difference.** javac takes any overload where part of an argument is of no known type, or for a
// method reference, whose target may be of none. Such a pick is `alone overload` only where what the first reading bound
// could have been picked as well: it is written, has the same name, and the class that javac looked in has it, not
// overridden (`isOverload`). Any other pick is a `without` row, whatever is unknown.
//
// Pinned by: `just precision small`, whose counts are pinned (tools/jfl-bench/precision/small.json) and which first compares its rows
// for tools/javac-bindings/imports with expected.tsv, and for the second
// reading by `just precision lombok`, which first compares its rows for tools/javac-bindings/lombok with expected.tsv.

import com.sun.source.tree.ClassTree;
import com.sun.source.tree.CompilationUnitTree;
import com.sun.source.tree.IdentifierTree;
import com.sun.source.tree.ImportTree;
import com.sun.source.tree.MemberReferenceTree;
import com.sun.source.tree.MemberSelectTree;
import com.sun.source.tree.MethodInvocationTree;
import com.sun.source.tree.MethodTree;
import com.sun.source.tree.NewClassTree;
import com.sun.source.tree.Tree;
import com.sun.source.tree.VariableTree;
import com.sun.source.util.SourcePositions;
import com.sun.source.util.TreeScanner;
import com.sun.source.util.Trees;
import com.sun.tools.javac.api.BasicJavacTask;
import com.sun.tools.javac.code.Flags;
import com.sun.tools.javac.code.Kinds;
import com.sun.tools.javac.code.Symbol;
import com.sun.tools.javac.code.Type;
import com.sun.tools.javac.code.TypeTag;
import com.sun.tools.javac.code.Types;
import com.sun.tools.javac.tree.JCTree;
import com.sun.tools.javac.tree.TreeInfo;
import com.sun.tools.javac.util.Name;
import java.io.BufferedWriter;
import java.io.IOException;
import java.io.PrintWriter;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Deque;
import java.util.HashMap;
import java.util.HashSet;
import java.util.IdentityHashMap;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Stream;
import javax.tools.JavaCompiler;
import javax.tools.StandardJavaFileManager;
import javax.tools.ToolProvider;

public final class CorpusBindings {
  /** javac 21 stops at an assertion in some files with errors; the next call goes on after it. */
  private static final int ATTEMPTS = 1000;

  /** What javac has as a variable and the language as a keyword; `this(...)` calls a constructor and stays. */
  private static final Set<String> KEYWORDS = Set.of("this", "super", "class");

  private static final String UNKNOWN = "unknown";

  private static final String LOMBOK = "lombok.launch.AnnotationProcessorHider$AnnotationProcessor";

  private final PrintWriter out;
  private final SourcePositions positions;
  private final Types types;
  private final Map<Symbol, Integer> ids = new IdentityHashMap<>();
  /** The place of each declaration, by its number. */
  private final List<String> places = new ArrayList<>();
  /** Each place's binding, first come: a symbol, or null where javac cannot judge. */
  private final Map<String, Symbol> uses = new LinkedHashMap<>();
  /** The places of a member that its type, known whole, does not have. */
  private final Set<String> missing = new HashSet<>();
  /** In the second reading, what javac picked at a place among overloads, with a type that it does not know. */
  private final Map<String, Pick> picks = new HashMap<>();
  /** The places of what is no declaration above, with its kind. */
  private final Map<String, String> others = new LinkedHashMap<>();
  /** The places of a compact constructor's unwritten parameters, with the record's component. */
  private final Map<String, Symbol> components = new LinkedHashMap<>();
  /** The places of a static import's name that names several members. */
  private final Map<String, List<Symbol>> imports = new LinkedHashMap<>();
  private final List<String> read = new ArrayList<>();
  private final List<Symbol[]> overrides = new ArrayList<>();
  /** What a class has for a method of a type above it, each pair once a class: the method, and the one above. */
  private final List<Symbol[]> implementations = new ArrayList<>();
  /** The methods that the files declare, by class and name. */
  private final Map<Symbol, Map<Name, List<Symbol>>> methods = new IdentityHashMap<>();
  private final Set<String> tops = new HashSet<>();
  /** The top-level classes that the files declare more than once. */
  private final Set<String> twice = new HashSet<>();
  /** The names and declarations the parser read, by identity, or null where no processor ran: then all are. */
  private final Set<Tree> written;
  /** Whether this is the second reading, without the processor, where types are unknown for want of a generated member. */
  private final boolean second;
  /** What each call of `written` calls, as the parser read it: Lombok puts another method there in place. */
  private final Map<Tree, JCTree> calls;
  /** What the processor declared. */
  private final Set<Symbol> added = Collections.newSetFromMap(new IdentityHashMap<>());

  /** A method that javac picked, and the class it looked in: null for a name that is imported. */
  private record Pick(Symbol method, Symbol.TypeSymbol in) {}

  /** `out` is null where the rows are not written. */
  private CorpusBindings(
      PrintWriter out,
      SourcePositions positions,
      Types types,
      Set<Tree> written,
      Map<Tree, JCTree> calls,
      boolean second) {
    this.out = out;
    this.positions = positions;
    this.types = types;
    this.written = written;
    this.calls = calls;
    this.second = second;
  }

  public static void main(String[] args) throws IOException {
    if (args.length < 2 || args.length > 4) {
      System.err.println("usage: CorpusBindings ROOT OUT [LOMBOK SCRATCH | LIBRARIES] <list");
      System.exit(2);
    }
    Path root = Path.of(args[0]).toRealPath();
    List<Path> files = new ArrayList<>();
    for (String name : new String(System.in.readAllBytes(), StandardCharsets.UTF_8).split("\0")) {
      if (!name.isEmpty()) {
        files.add(root.resolve(name));
      }
    }
    boolean lombok = args.length == 4;
    try (PrintWriter out =
        new PrintWriter(
            new BufferedWriter(Files.newBufferedWriter(Path.of(args[1]), StandardCharsets.UTF_8)))) {
      if (!lombok) {
        // An empty classpath: by default javac takes the working directory's.
        String libraries = args.length == 3 ? args[2] : "";
        read(root, files, List.of("-classpath", libraries, "-proc:none"), false, out).write();
        return;
      }
      // Only the places are kept of the first reading, so that its trees are gone before the second.
      Map<String, Integer> used = new LinkedHashMap<>();
      Set<String> seen = new HashSet<>();
      List<String> declared = with(root, files, args[2], args[3], out, used, seen);
      read(root, files, List.of("-classpath", args[2], "-proc:none"), false, null)
          .without(used, seen, declared, out);
    }
  }

  /** Reads and writes with Lombok's processor; `used` gets each use of a declaration, with its number, and `seen` the
   * place of each row of a name. Returns the declarations' places, by number. */
  private static List<String> with(
      Path root,
      List<Path> files,
      String jar,
      String scratch,
      PrintWriter out,
      Map<String, Integer> used,
      Set<String> seen)
      throws IOException {
    CorpusBindings bindings =
        read(
            root,
            files,
            List.of("-classpath", jar, "-processorpath", jar, "-processor", LOMBOK, "-d", scratch),
            true,
            out);
    bindings.write();
    if (bindings.added.isEmpty()) {
      System.err.println("javac: Lombok added nothing: its processor did not run");
      System.exit(1);
    }
    seen.addAll(bindings.uses.keySet());
    seen.addAll(bindings.others.keySet());
    seen.addAll(bindings.components.keySet());
    seen.addAll(bindings.imports.keySet());
    bindings.uses.forEach(
        (place, symbol) -> {
          Integer id = symbol == null || bindings.isTwice(symbol) ? null : bindings.declared(symbol);
          if (id != null) {
            used.put(place, id);
          }
        });
    return bindings.places;
  }

  /** Attributes `files`, by Lombok's processor when `lombok`. */
  private static CorpusBindings read(
      Path root, List<Path> files, List<String> more, boolean lombok, PrintWriter out)
      throws IOException {
    JavaCompiler javac = ToolProvider.getSystemJavaCompiler();
    StandardJavaFileManager manager =
        javac.getStandardFileManager(null, Locale.ROOT, StandardCharsets.UTF_8);
    List<String> options =
        new ArrayList<>(
            List.of("-implicit:none", "-nowarn", "--release", "21", "-XDshould-stop.ifError=FLOW"));
    options.addAll(more);
    // What a processor says, as that it left a `@Delegate` of an unknown type out; the rest is of missing libraries.
    Map<String, Integer> said = new TreeMap<>();
    BasicJavacTask task =
        (BasicJavacTask)
            javac.getTask(null, manager,
                d -> {
                  if (lombok && d.getCode() != null && d.getCode().contains("proc.messager")) {
                    said.merge(d.getKind() + ": " + d.getMessage(Locale.ROOT), 1, Integer::sum);
                  }
                },
                options, null,
                manager.getJavaFileObjectsFromPaths(files));
    List<CompilationUnitTree> units = new ArrayList<>();
    task.parse().forEach(units::add);
    // Before `analyze`, which runs the processor: it changes these trees in place.
    Map<Tree, JCTree> calls = new IdentityHashMap<>();
    Set<Tree> written = lombok ? names(units, calls) : null;
    int stops = 0;
    while (true) {
      try {
        task.analyze();
        break;
      } catch (AssertionError | RuntimeException e) {
        if (++stops == ATTEMPTS) {
          throw e;
        }
      }
    }
    CorpusBindings bindings =
        new CorpusBindings(
            out,
            Trees.instance(task).getSourcePositions(),
            Types.instance(task.getContext()),
            written,
            calls,
            out == null);
    units.forEach(bindings::overloads);
    for (CompilationUnitTree unit : units) {
      String in = unit.getPackageName() == null ? "" : unit.getPackageName() + ".";
      for (Tree top : unit.getTypeDecls()) {
        if (top instanceof ClassTree type && !bindings.tops.add(in + type.getSimpleName())) {
          bindings.twice.add(in + type.getSimpleName());
        }
      }
      bindings.new Unit(unit, root).scan(unit, null);
    }
    System.err.println(
        "javac: " + units.size() + " files, " + bindings.ids.size() + " declarations, "
            + bindings.uses.size() + " uses, " + bindings.added.size()
            + " declarations added by Lombok; stopped and went on " + stops + " times");
    said.forEach((message, times) -> System.err.println("  Lombok says " + times + " times " + message));
    return bindings;
  }

  /** Writes a row for each of `used` that is bound otherwise here, or that is not judged, and for each name here that is
   * not in `seen`. `first` has the places of the first reading's declarations, by number. */
  private void without(
      Map<String, Integer> used, Set<String> seen, List<String> first, PrintWriter to) {
    Map<String, Integer> numbers = new HashMap<>();
    for (int id = 0; id < first.size(); id++) {
      numbers.putIfAbsent(first.get(id), id);
    }
    Map<String, Symbol> here = new HashMap<>();
    ids.forEach((symbol, id) -> here.putIfAbsent(places.get(id), symbol));
    int otherwise = 0;
    int overloads = 0;
    int unknown = 0;
    for (Map.Entry<String, Integer> use : used.entrySet()) {
      String place = use.getKey();
      Symbol bound = uses.get(place);
      Pick pick = picks.get(place);
      boolean missed =
          missing.contains(place) || !others.getOrDefault(place, UNKNOWN).equals(UNKNOWN);
      if (bound == null && pick != null) {
        if (isOverload(here.get(first.get(use.getValue())), pick)) {
          to.println("alone\toverload\t" + place);
          overloads++;
          continue;
        }
        bound = pick.method();
      }
      if (bound == null ? !missed : isTwice(bound)) {
        to.println("alone\ttype\t" + place);
        unknown++;
        continue;
      }
      Integer id = bound == null ? null : declared(bound);
      // A declaration that the first reading has not is none of its numbers: `-`.
      Integer other = id == null ? null : numbers.get(places.get(id));
      if (!use.getValue().equals(other)) {
        to.println("without\t" + (other == null ? "-" : other) + "\t" + place);
        otherwise++;
      }
    }
    Set<String> names = new LinkedHashSet<>(uses.keySet());
    names.addAll(others.keySet());
    names.addAll(components.keySet());
    names.removeAll(seen);
    for (String place : names) {
      Symbol bound = uses.get(place);
      Integer id = bound == null || isTwice(bound) ? null : declared(bound);
      Integer other = id == null ? null : numbers.get(places.get(id));
      to.println("moved\t" + (other == null ? "-" : other) + "\t" + place);
    }
    System.err.println(
        "javac without Lombok: " + otherwise + " uses bound otherwise; not judged: " + overloads
            + " among overloads, " + unknown + " for want of a type; "
            + names.size() + " names that Lombok took away");
  }

  /** Keeps the methods of `unit`, by class and name. */
  private void overloads(CompilationUnitTree unit) {
    new TreeScanner<Void, Void>() {
      @Override
      public Void visitMethod(MethodTree tree, Void unused) {
        Symbol.MethodSymbol method = ((JCTree.JCMethodDecl) tree).sym;
        if (method != null) {
          methods
              .computeIfAbsent(method.owner, owner -> new HashMap<>())
              .computeIfAbsent(method.name, name -> new ArrayList<>())
              .add(method);
        }
        return super.visitMethod(tree, unused);
      }
    }.scan(unit, null);
  }

  /** The members `name` of `type` itself, with the methods that javac left out of it: where a parameter's type is unknown, it
   * takes two overloads for one declared twice, and keeps the first. */
  private Set<Symbol> membersOf(Symbol.TypeSymbol type, Name name) {
    Set<Symbol> found = Collections.newSetFromMap(new IdentityHashMap<>());
    type.members().getSymbolsByName(name).forEach(found::add);
    found.addAll(methods.getOrDefault(type, Map.of()).getOrDefault(name, List.of()));
    return found;
  }

  /** Whether `bound` could have been picked where javac made `pick`: it is the same method, or another of the name that
   * the class javac looked in has too. One that is overridden there is none of its methods, and a class has no
   * constructor but its own; no case holds that, since Lombok cannot make a written `new X` mean another written class. */
  private boolean isOverload(Symbol bound, Pick pick) {
    if (bound == pick.method()) {
      return true;
    }
    if (!(bound instanceof Symbol.MethodSymbol one) || one.name != pick.method().name) {
      return false;
    }
    Symbol.TypeSymbol in = pick.in();
    if (one.isConstructor() || in == null) {
      return one.owner == pick.method().owner;
    }
    if (!one.isMemberOf(in, types)) {
      return false;
    }
    for (Type above : types.closure(in.type)) {
      for (Symbol other : above.tsym.members().getSymbolsByName(one.name)) {
        if (other != one
            && other instanceof Symbol.MethodSymbol method
            && method.overrides(one, in, types, false)) {
          return false;
        }
      }
    }
    return true;
  }

  /** The trees of `units` that name something, by identity; `calls` gets what each call calls. */
  private static Set<Tree> names(List<CompilationUnitTree> units, Map<Tree, JCTree> calls) {
    Set<Tree> found = Collections.newSetFromMap(new IdentityHashMap<>());
    TreeScanner<Void, Void> scanner =
        new TreeScanner<>() {
          @Override
          public Void scan(Tree tree, Void unused) {
            if (tree instanceof ClassTree
                || tree instanceof MethodTree
                || tree instanceof VariableTree
                || tree instanceof IdentifierTree
                || tree instanceof MemberSelectTree
                || tree instanceof MemberReferenceTree) {
              found.add(tree);
            } else if (tree instanceof JCTree.JCMethodInvocation call) {
              calls.put(call, TreeInfo.skipParens(call.meth));
            }
            return super.scan(tree, unused);
          }
        };
    units.forEach(unit -> scanner.scan(unit, null));
    return found;
  }

  private boolean isWritten(Tree tree) {
    return written == null || written.contains(tree);
  }

  /** Whether Lombok declared `symbol`, or a type around it: javac gives such a type members of its own. */
  private boolean isAdded(Symbol symbol) {
    for (Symbol at = symbol; at != null && !(at instanceof Symbol.PackageSymbol); at = at.owner) {
      if (added.contains(at)) {
        return true;
      }
    }
    return false;
  }

  /** A `generated` row's kind, owner and name. */
  private static String described(Symbol symbol) {
    Symbol owner = symbol instanceof Symbol.ClassSymbol ? symbol : symbol.owner;
    boolean constructor = symbol instanceof Symbol.MethodSymbol method && method.isConstructor();
    String kind =
        symbol instanceof Symbol.ClassSymbol
            ? "type"
            : constructor ? "constructor" : symbol instanceof Symbol.MethodSymbol ? "method" : "field";
    return String.join(
        "\t", kind, owner.flatName(), constructor ? owner.name.toString() : symbol.name.toString());
  }

  private void write() {
    uses.forEach(
        (place, symbol) -> {
          Integer id = symbol == null ? null : declared(symbol);
          if (symbol == null || isTwice(symbol)) {
            out.println("unbound\t" + place);
          } else if (id != null) {
            out.println("use\t" + id + "\t" + place + (added.contains(symbol) ? "\tgenerated" : ""));
          } else if (isAdded(symbol)) {
            out.println("generated\t" + described(symbol) + "\t" + place);
          } else {
            out.println("outside\t" + place);
          }
        });
    others.forEach(
        (place, kind) -> {
          if (!uses.containsKey(place)) {
            out.println(kind.equals(UNKNOWN) ? "unbound\t" + place : "local\t" + place + "\t" + kind);
          }
        });
    components.forEach(
        (place, field) -> {
          Integer id = ids.get(field);
          if (!uses.containsKey(place)) {
            out.println(id == null ? "unbound\t" + place : "component\t" + id + "\t" + place);
          }
        });
    imports.forEach(
        (place, members) -> {
          Set<Integer> numbers = new LinkedHashSet<>();
          for (Symbol member : members) {
            Integer id = declared(member);
            if (id != null) {
              numbers.add(id);
            }
          }
          if (members.stream().anyMatch(this::isTwice)) {
            out.println("unbound\t" + place);
          } else if (numbers.isEmpty()) {
            Symbol added = members.stream().filter(this::isAdded).findFirst().orElse(null);
            out.println((added == null ? "outside\t" : "generated\t" + described(added) + "\t") + place);
          } else {
            out.println(
                "imports\t" + String.join(",", numbers.stream().sorted().map(String::valueOf).toList()) + "\t" + place);
          }
        });
    // Last: the reader numbers the files as it meets them, and its samples follow the numbers.
    read.forEach(file -> out.println("file\t" + file));
    for (Symbol[] pair : overrides) {
      Integer from = ids.get(pair[0]);
      Integer to = ids.get(pair[1]);
      if (from != null && to != null) {
        out.println("overrides\t" + from + "\t" + to);
      }
    }
    // Which methods Lombok added is known once every file was read.
    Set<String> implemented = new LinkedHashSet<>();
    for (Symbol[] pair : implementations) {
      Integer to = ids.get(pair[1]);
      if (to != null && added.contains(pair[0]) && !isTwice(pair[0]) && !isTwice(pair[1])) {
        implemented.add(pair[0].owner.flatName() + "\t" + pair[0].name + "\t" + to);
      }
    }
    implemented.forEach(row -> out.println("implements\t" + row));
  }

  /** Whether the files declare `symbol`'s top-level class more than once, in two modules: javac, which
   * reads them all as one, takes the first for every use. */
  private boolean isTwice(Symbol symbol) {
    Symbol top = symbol;
    while (top != null && !(top.owner instanceof Symbol.PackageSymbol)) {
      top = top.owner; // null at last for what no class has, as an array's length
    }
    return top != null && twice.contains(top.flatName().toString());
  }

  /** The record's component that `symbol` is the unwritten parameter of, or null. */
  private static Symbol component(Symbol symbol) {
    if (symbol instanceof Symbol.VarSymbol
        && symbol.owner instanceof Symbol.MethodSymbol method
        && (method.flags() & Flags.COMPACT_RECORD_CONSTRUCTOR) != 0
        && (symbol.flags() & Flags.PARAMETER) != 0) {
      for (Symbol member : method.owner.members().getSymbolsByName(symbol.name)) {
        if (member instanceof Symbol.VarSymbol && !member.isStatic()) {
          return member;
        }
      }
    }
    return null;
  }

  /** Whether `type`, or what a method of it returns, is the one javac puts where it gave up. */
  private static boolean isUnknown(Type type) {
    return type == null
        || type.hasTag(TypeTag.UNKNOWN)
        || type instanceof Type.MethodType method && isUnknown(method.getReturnType());
  }

  /** The declaration of the files a reader of `symbol` is sent to, or null when none is. */
  private Integer declared(Symbol symbol) {
    Integer id = ids.get(symbol);
    if (id == null && symbol instanceof Symbol.MethodSymbol method) {
      if (method.isConstructor()) {
        return ids.get(method.owner);
      }
      // A record's accessor alone: elsewhere a field may have the name of a method that is not written,
      // as an enum's `values`, or one that Lombok added.
      if (method.params().isEmpty()
          && !added.contains(method)
          && method.owner instanceof Symbol.ClassSymbol owner
          && (owner.flags() & Flags.RECORD) != 0) {
        for (Symbol member : owner.members().getSymbolsByName(method.name)) {
          if (member instanceof Symbol.VarSymbol) {
            return ids.get(member);
          }
        }
      }
    }
    return id;
  }

  private final class Unit extends TreeScanner<Void, Void> {
    private final CompilationUnitTree unit;
    private final String path;
    private final String text;
    private final int[] byteAt;
    /** The classes around, the innermost first. */
    private final Deque<Symbol.TypeSymbol> around = new ArrayDeque<>();
    /** The methods called with an argument of no known type. */
    private final Set<Tree> unsure = Collections.newSetFromMap(new IdentityHashMap<>());

    Unit(CompilationUnitTree unit, Path root) throws IOException {
      this.unit = unit;
      Path file = Path.of(unit.getSourceFile().toUri());
      this.path = root.relativize(file.toRealPath()).toString();
      this.text = unit.getSourceFile().getCharContent(true).toString();
      this.byteAt = new int[text.length() + 1];
      int at = 0;
      for (int i = 0; i < text.length(); i++) {
        byteAt[i] = at;
        char c = text.charAt(i);
        // Each half of a surrogate pair counts two of its four bytes.
        at += c < 0x80 ? 1 : c < 0x800 || Character.isSurrogate(c) ? 2 : 3;
      }
      byteAt[text.length()] = at;
      read.add(path);
    }

    /** Declares `symbol`, named `name` first at or after char `from`. */
    private void declare(Symbol symbol, String kind, String name, int from) {
      if (symbol == null || name.isEmpty() || from < 0) {
        return;
      }
      Matcher found =
          Pattern.compile("(?<![\\w$])" + Pattern.quote(name) + "(?![\\w$])").matcher(text);
      if (!found.find(Math.min(from, text.length()))) {
        return;
      }
      Symbol owner = symbol instanceof Symbol.ClassSymbol ? symbol : symbol.owner;
      int id = ids.size();
      if (ids.putIfAbsent(symbol, id) == null) {
        String place = path + "\t" + byteAt[found.start()];
        places.add(place);
        if (out != null) {
          out.println(
              String.join("\t", "decl", String.valueOf(id), kind, owner.flatName(), name, place));
        }
      }
    }

    /** A use at char `at` of what `tree` writes there as `name`; javac also puts trees it made up at such places,
     * and Lombok its own. */
    private void use(Tree tree, Symbol symbol, String name, int at, boolean judged) {
      use(tree, symbol, name, at, judged, null);
    }

    /** The same, of a member selected from the type `from`, or of a plain name where that is null. */
    private void use(Tree tree, Symbol symbol, String name, int at, boolean judged, Type from) {
      if (at < 0
          || !isWritten(tree)
          || !text.startsWith(name, at)
          || symbol instanceof Symbol.VarSymbol && KEYWORDS.contains(name)) {
        return;
      }
      String other =
          symbol instanceof Symbol.PackageSymbol p
              // A name javac finds nothing for may be a package's: that is a guess.
              ? p.exists() ? "package" : UNKNOWN
              : symbol instanceof Symbol.TypeVariableSymbol
                  ? "type-variable"
                  : symbol instanceof Symbol.VarSymbol v && !(v.owner instanceof Symbol.ClassSymbol)
                      ? "variable"
                      : null;
      Symbol component = component(symbol);
      if (component != null) {
        components.putIfAbsent(path + "\t" + byteAt[at], component);
        return;
      }
      if (other != null) {
        others.putIfAbsent(path + "\t" + byteAt[at], other);
        return;
      }
      boolean bound =
          judged
              && symbol != null
              && symbol.kind != Kinds.Kind.ERR
              && !isUnknown(symbol.type)
              && !(symbol instanceof Symbol.ClassSymbol && symbol.type.isErroneous());
      String place = path + "\t" + byteAt[at];
      // Not `putIfAbsent`, which would replace a binding javac cannot judge.
      if (!uses.containsKey(place)) {
        uses.put(place, bound ? symbol.baseSymbol() : null);
        if (second && !judged && symbol instanceof Symbol.MethodSymbol) {
          Symbol method = symbol.baseSymbol();
          // Of a type variable, its bound: javac has no answer to what a variable is a member of.
          Symbol.TypeSymbol in = from == null ? holder(method) : types.skipTypeVars(from, false).tsym;
          picks.put(place, new Pick(method, in));
        }
      }
    }

    /** The class around that a plain call of `method` looks in: the innermost that has it. */
    private Symbol.TypeSymbol holder(Symbol method) {
      return around.stream().filter(type -> method.isMemberOf(type, types)).findFirst().orElse(null);
    }

    private int start(JCTree tree) {
      return (int) positions.getStartPosition(unit, tree);
    }

    private int end(JCTree tree) {
      return (int) positions.getEndPosition(unit, tree);
    }

    private int afterModifiers(JCTree tree, JCTree.JCModifiers modifiers) {
      return Math.max(start(tree), end(modifiers));
    }

    @Override
    public Void visitClass(ClassTree tree, Void unused) {
      JCTree.JCClassDecl type = (JCTree.JCClassDecl) tree;
      if (isWritten(tree)) {
        declare(type.sym, "type", type.name.toString(), afterModifiers(type, type.mods));
      } else if (type.sym != null) {
        added.add(type.sym);
      }
      if (type.sym == null) {
        return super.visitClass(tree, unused);
      }
      implementations(type.sym);
      around.push(type.sym);
      super.visitClass(tree, unused);
      around.pop();
      return null;
    }

    /** What `type`, a class, has for each method of the types above it. */
    private void implementations(Symbol.ClassSymbol type) {
      if (type.isInterface()) {
        return;
      }
      for (Type above : types.closure(type.type)) {
        if (above.tsym == type || !(above.tsym instanceof Symbol.ClassSymbol)) {
          continue;
        }
        for (Symbol member : above.tsym.members().getSymbols()) {
          if (member instanceof Symbol.MethodSymbol method && !method.isStatic() && !method.isConstructor()) {
            Symbol.MethodSymbol by = method.implementation(type, types, false);
            if (by != null && by != method) {
              implementations.add(new Symbol[] {by, method});
            }
          }
        }
      }
    }

    @Override
    public Void visitMethod(MethodTree tree, Void unused) {
      JCTree.JCMethodDecl method = (JCTree.JCMethodDecl) tree;
      if (method.sym != null && (method.mods.flags & Flags.GENERATEDCONSTR) == 0) {
        Symbol.MethodSymbol symbol = method.sym;
        if (!isWritten(tree)) {
          added.add(symbol);
        } else if (symbol.isConstructor()) {
          declare(symbol, "constructor", symbol.owner.name.toString(), method.pos);
        } else {
          declare(symbol, "method", symbol.name.toString(), method.pos);
          overridden(symbol);
        }
      }
      return super.visitMethod(tree, unused);
    }

    private void overridden(Symbol.MethodSymbol method) {
      if (method.isStatic() || !(method.owner instanceof Symbol.ClassSymbol owner)) {
        return;
      }
      for (Type above : types.closure(owner.type)) {
        if (above.tsym == owner || !(above.tsym instanceof Symbol.ClassSymbol)) {
          continue;
        }
        for (Symbol other : above.tsym.members().getSymbolsByName(method.name)) {
          if (other instanceof Symbol.MethodSymbol && method.overrides(other, owner, types, false)) {
            overrides.add(new Symbol[] {method, other});
          }
        }
      }
    }

    @Override
    public Void visitVariable(VariableTree tree, Void unused) {
      JCTree.JCVariableDecl field = (JCTree.JCVariableDecl) tree;
      if (field.sym != null && field.sym.owner instanceof Symbol.ClassSymbol && !isWritten(tree)) {
        added.add(field.sym);
      } else if (field.sym != null && field.sym.owner instanceof Symbol.ClassSymbol) {
        // javac's position of an enum constant is its annotation's or its comment's.
        boolean constant = (field.sym.flags() & Flags.ENUM) != 0;
        int from = constant ? afterModifiers(field, field.mods) : field.pos;
        declare(field.sym, "field", field.name.toString(), from);
      }
      return super.visitVariable(tree, unused);
    }

    @Override
    public Void visitMethodInvocation(MethodInvocationTree tree, Void unused) {
      JCTree.JCMethodInvocation call = (JCTree.JCMethodInvocation) tree;
      JCTree called = TreeInfo.skipParens(call.meth);
      if (called instanceof JCTree.JCFieldAccess select
          && call.args.stream().anyMatch(a -> !isKnown(a) || holdsUnknown(a))) {
        unsure.add(select);
      }
      JCTree wrote = calls.getOrDefault(tree, called);
      boolean guessed = guessed(TreeInfo.symbol(called), call.args);
      // The name that is written calls what Lombok put in its place, as `Ext.say(t)` for `t.say()`.
      if (guessed || wrote != called) {
        if (wrote instanceof JCTree.JCIdent name) {
          use(name, TreeInfo.symbol(called), name.name.toString(), start(name), !guessed);
        } else if (wrote instanceof JCTree.JCFieldAccess select) {
          int at = end(select) - select.name.length();
          Type from = select.selected.type;
          use(select, TreeInfo.symbol(called), select.name.toString(), at, !guessed, from);
        }
      }
      return super.visitMethodInvocation(tree, unused);
    }

    /** Whether javac found the type of `argument`; it leaves some without one when it gives a call up. */
    private boolean isKnown(JCTree.JCExpression argument) {
      Type type = argument.type;
      return type != null
          && !type.isErroneous()
          && !type.hasTag(TypeTag.NONE)
          && !type.hasTag(TypeTag.DEFERRED);
    }

    /** Whether the class that `selected` is of is known with every supertype, so that a member it has not is
     * missing. */
    private boolean isWhole(JCTree.JCExpression selected) {
      Type type = selected.type;
      if (type == null || !type.hasTag(TypeTag.CLASS) || type.isErroneous()) {
        return false;
      }
      for (Type above : types.closure(type)) {
        if (types.supertype(above).isErroneous()
            || types.interfaces(above).stream().anyMatch(Type::isErroneous)) {
          return false;
        }
      }
      return true;
    }

    /** Whether javac took `called` among overloads with a type it does not know, an argument's or a
     * parameter's: any would do, and it takes one. */
    private boolean guessed(Symbol called, List<JCTree.JCExpression> arguments) {
      return guessed(
          called,
          arguments.stream().anyMatch(a -> a.type == null || a.type.isErroneous())
              || second && arguments.stream().anyMatch(this::holdsUnknown));
    }

    /** Whether an expression inside `argument` has no known type: `a == null ? null : a.getX()`, without `getX`. */
    private boolean holdsUnknown(JCTree argument) {
      boolean[] found = {false};
      new TreeScanner<Void, Void>() {
        @Override
        public Void scan(Tree tree, Void unused) {
          if (tree instanceof JCTree.JCExpression expression
              && (expression.type == null || expression.type.isErroneous())) {
            found[0] = true;
          }
          return super.scan(tree, unused);
        }
      }.scan(argument, null);
      return found[0];
    }

    /** The same, with whether an argument is `unknown`. */
    private boolean guessed(Symbol called, boolean unknown) {
      if (!(called instanceof Symbol.MethodSymbol method)
          || !(method.owner instanceof Symbol.ClassSymbol owner)) {
        return false;
      }
      int overloads = 0;
      for (Type above : types.closure(owner.type)) {
        for (Symbol member : membersOf(above.tsym, method.name)) {
          if (member instanceof Symbol.MethodSymbol other
              // Of one class, no method overrides another, though javac says so where a parameter's type is unknown.
              && (other.owner == method.owner
                  || isTakenForSame(method, other, owner)
                  || !method.overrides(other, owner, types, false))) {
            overloads++;
            unknown |= other.type.getParameterTypes().stream().anyMatch(Type::isErroneous);
          }
        }
        if (method.isConstructor()) {
          break;
        }
      }
      return unknown && overloads > 1;
    }

    /** Whether javac takes the parameters of the two, as `in` has them, for the same though a type among them is unknown and they are
     * not alike: then neither is known to stand in the other's place.
     *
     * <p>They are alike when their texts are, which has two edges. One type written in two ways ({@code Foo} and {@code lib.Foo}, unknown
     * both) leaves an override out of what is judged. Two unknown types of one simple name are taken for one, so such a call is still
     * judged by javac's guess. */
    private boolean isTakenForSame(Symbol one, Symbol other, Symbol.TypeSymbol in) {
      Type written = types.memberType(in.type, one);
      Type above = types.memberType(in.type, other);
      List<Type> its = written.getParameterTypes();
      List<Type> others = above.getParameterTypes();
      return Stream.concat(its.stream(), others.stream()).anyMatch(Type::isErroneous)
          && !its.toString().equals(others.toString())
          && types.isSubSignature(written, above);
    }

    @Override
    public Void visitImport(ImportTree tree, Void unused) {
      if (!tree.isStatic()
          || !(tree.getQualifiedIdentifier() instanceof JCTree.JCFieldAccess select)
          || select.name.contentEquals("*")) {
        return super.visitImport(tree, unused);
      }
      List<Symbol> members = imported(select);
      int at = end(select) - select.name.length();
      if (members.size() > 1) {
        if (isWritten(select) && at >= 0) {
          imports.putIfAbsent(path + "\t" + byteAt[at], members);
        }
      } else {
        if (members.isEmpty() && at >= 0 && isWhole(select.selected)) {
          missing.add(path + "\t" + byteAt[at]);
        }
        use(select, members.isEmpty() ? null : members.get(0), select.name.toString(), at, true);
      }
      return scan(select.selected, unused);
    }

    /** The static members that `select`, the name of a static import, names: none where its class is not known whole. */
    private List<Symbol> imported(JCTree.JCFieldAccess select) {
      List<Symbol> found = new ArrayList<>();
      if (!isWhole(select.selected)) {
        return found;
      }
      Symbol.TypeSymbol in = select.selected.type.tsym;
      for (Type above : types.closure(in.type)) {
        for (Symbol member : membersOf(above.tsym, select.name)) {
          if (member.isStatic()
              && (member.isMemberOf(in, types)
                  || member.isInheritedIn(in, types)
                      && found.stream().anyMatch(below -> isTakenForSame(below, member, in)))
              && isAccessible(member)) {
            found.add(member);
          }
        }
      }
      return found;
    }

    /** Whether an import of this file may name `member`: no class around an import inherits what is `protected`, and what is
     * `private` is seen in the body of its outermost class alone, not in an import of the same file (JLS 6.6.1). */
    private boolean isAccessible(Symbol member) {
      if ((member.flags() & Flags.PUBLIC) != 0) {
        return true;
      }
      return (member.flags() & Flags.PRIVATE) == 0
          && member.packge() == ((JCTree.JCCompilationUnit) unit).packge;
    }

    @Override
    public Void visitIdentifier(IdentifierTree tree, Void unused) {
      JCTree.JCIdent name = (JCTree.JCIdent) tree;
      use(name, name.sym, name.name.toString(), start(name), true);
      return null;
    }

    @Override
    public Void visitMemberSelect(MemberSelectTree tree, Void unused) {
      JCTree.JCFieldAccess select = (JCTree.JCFieldAccess) tree;
      int at = end(select) - select.name.length();
      if (at >= 0
          && select.sym != null
          && select.sym.kind == Kinds.Kind.ERR
          && !unsure.contains(select)
          && isWhole(select.selected)) {
        missing.add(path + "\t" + byteAt[at]);
      }
      use(select, select.sym, select.name.toString(), at, true);
      return super.visitMemberSelect(tree, unused);
    }

    @Override
    public Void visitMemberReference(MemberReferenceTree tree, Void unused) {
      JCTree.JCMemberReference reference = (JCTree.JCMemberReference) tree;
      if (tree.getMode() == MemberReferenceTree.ReferenceMode.INVOKE) {
        String name = reference.name.toString();
        boolean judged = !guessed(reference.sym, second);
        int at = end(reference) - name.length();
        use(reference, reference.sym, name, at, judged, reference.expr.type);
      } else {
        created(reference.expr, reference.sym, !guessed(reference.sym, second));
      }
      return super.visitMemberReference(tree, unused);
    }

    /** An instance creation of the type `written`; an array's (`T[]::new`) names no constructor. */
    private void created(JCTree written, Symbol constructor, boolean judged) {
      JCTree named = written;
      while (true) {
        if (named instanceof JCTree.JCTypeApply applied) {
          named = applied.clazz;
        } else if (named instanceof JCTree.JCAnnotatedType annotated) {
          named = annotated.underlyingType;
        } else {
          break;
        }
      }
      if (named instanceof JCTree.JCIdent name) {
        use(name, constructor, name.name.toString(), start(name), judged);
      } else if (named instanceof JCTree.JCFieldAccess select) {
        use(select, constructor, select.name.toString(), end(select) - select.name.length(), judged);
      }
    }

    @Override
    public Void visitNewClass(NewClassTree tree, Void unused) {
      JCTree.JCNewClass creation = (JCTree.JCNewClass) tree;
      Symbol constructor = creation.constructor;
      if (creation.def != null) {
        constructor = bodyless(creation);
      }
      created(creation.clazz, constructor, !guessed(constructor, creation.args));
      if (creation.def == null) {
        return super.visitNewClass(tree, unused);
      }
      scan(creation.encl, unused);
      scan(creation.clazz, unused);
      scan(creation.args, unused);
      if (creation.def.sym != null) {
        around.push(creation.def.sym);
      }
      for (JCTree member : creation.def.defs) {
        if (!TreeInfo.isConstructor(member)) {
          scan(member, unused);
        }
      }
      if (creation.def.sym != null) {
        around.pop();
      }
      return null;
    }

    /** What `new T(...) { }` calls: `T`'s constructor, which the anonymous class's calls, or an interface `T`. */
    private Symbol bodyless(JCTree.JCNewClass creation) {
      Symbol named = TreeInfo.symbol(creation.clazz);
      for (JCTree member : creation.def.defs) {
        if (member instanceof JCTree.JCMethodDecl method
            && TreeInfo.isConstructor(method)
            && method.body != null) {
          for (JCTree.JCStatement statement : method.body.stats) {
            if (statement instanceof JCTree.JCExpressionStatement run
                && run.expr instanceof JCTree.JCMethodInvocation call) {
              Symbol called = TreeInfo.symbol(call.meth);
              return called != null && called.owner == named ? called : named;
            }
          }
        }
      }
      return named;
    }
  }
}
