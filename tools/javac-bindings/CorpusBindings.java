// The javac oracle of `just precision` (PREC-02): attributes many source files of a real repository
// at once with the running JDK's javac, errors and all (its libraries are not on the classpath), and
// writes where each name binds. Nothing it reads is built, run or kept; the output names places of the
// corpus, so it stays in the build directory and is never committed (doc/bench-corpus.md).
//
// Usage: java <EXPORTS> CorpusBindings.java ROOT OUT <list, the files relative to ROOT, NUL after each
// EXPORTS: --add-exports jdk.compiler/com.sun.tools.javac.{api,code,tree,util}=ALL-UNNAMED. The internal trees
// give each declaration's name position and bind what the public API leaves out in a file with errors.
//
// Output (UTF-8, LF, tab-separated), offsets the bytes of the files as written:
//   decl      ID  KIND  OWNER  NAME  PATH  AT     a declaration: type, constructor, method or field (enum
//                                       constants and record components included), its type's binary name, its name's place
//   use       ID  PATH  AT      a use bound to a declaration above
//   outside   PATH  AT          one bound to a declaration of the JDK: not in the files
//   unbound   PATH  AT          one javac cannot judge: its library is missing, or an argument's is, or two
//                                       modules declare its class
//   local     PATH  AT  KIND    one bound to what is no declaration above: a `variable` (a parameter too), a
//                                       `type-variable` or a `package`. Whoever names a declaration there is wrong
//   component ID  PATH  AT      one bound to the parameter a record's compact constructor takes unwritten: ID is
//                                       the component, the only place it has
//   file      PATH              a file read: a name in it without a row is one javac does not look at
//   overrides ID  ID            the first method overrides or implements the second
// A default constructor is its class, a record's implicit accessor its component, and an instance of an
// interface with a body the interface: what a reader is sent to. A place is written once, `new T(...)`
// as its constructor. `this`, `super` and `class` are left out, but where they call a constructor.
//
// Pinned by: `just precision small`, whose counts are pinned (tools/jfl-bench/precision/small.json).

import com.sun.source.tree.ClassTree;
import com.sun.source.tree.CompilationUnitTree;
import com.sun.source.tree.IdentifierTree;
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
import java.io.BufferedWriter;
import java.io.IOException;
import java.io.PrintWriter;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.IdentityHashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import javax.tools.JavaCompiler;
import javax.tools.StandardJavaFileManager;
import javax.tools.ToolProvider;

public final class CorpusBindings {
  /** javac 21 stops at an assertion in some files with errors; the next call goes on after it. */
  private static final int ATTEMPTS = 1000;

  /** What javac has as a variable and the language as a keyword; `this(...)` calls a constructor and stays. */
  private static final Set<String> KEYWORDS = Set.of("this", "super", "class");

  private static final String UNKNOWN = "unknown";

  private final PrintWriter out;
  private final SourcePositions positions;
  private final Types types;
  private final Map<Symbol, Integer> ids = new IdentityHashMap<>();
  /** Each place's binding, first come: a symbol, or null where javac cannot judge. */
  private final Map<String, Symbol> uses = new LinkedHashMap<>();
  /** The places of what is no declaration above, with its kind. */
  private final Map<String, String> others = new LinkedHashMap<>();
  /** The places of a compact constructor's unwritten parameters, with the record's component. */
  private final Map<String, Symbol> components = new LinkedHashMap<>();
  private final List<String> read = new ArrayList<>();
  private final List<Symbol[]> overrides = new ArrayList<>();
  private final Set<String> tops = new HashSet<>();
  /** The top-level classes that the files declare more than once. */
  private final Set<String> twice = new HashSet<>();

  private CorpusBindings(PrintWriter out, SourcePositions positions, Types types) {
    this.out = out;
    this.positions = positions;
    this.types = types;
  }

  public static void main(String[] args) throws IOException {
    if (args.length != 2) {
      System.err.println("usage: CorpusBindings ROOT OUT <list");
      System.exit(2);
    }
    Path root = Path.of(args[0]).toRealPath();
    List<Path> files = new ArrayList<>();
    for (String name : new String(System.in.readAllBytes(), StandardCharsets.UTF_8).split("\0")) {
      if (!name.isEmpty()) {
        files.add(root.resolve(name));
      }
    }
    JavaCompiler javac = ToolProvider.getSystemJavaCompiler();
    StandardJavaFileManager manager =
        javac.getStandardFileManager(null, Locale.ROOT, StandardCharsets.UTF_8);
    // An empty classpath: by default javac takes the working directory's.
    List<String> options =
        List.of("-proc:none", "-implicit:none", "-nowarn", "--release", "21", "-classpath", "",
            "-XDshould-stop.ifError=FLOW");
    BasicJavacTask task =
        (BasicJavacTask)
            javac.getTask(null, manager, d -> {}, options, null,
                manager.getJavaFileObjectsFromPaths(files));
    List<CompilationUnitTree> units = new ArrayList<>();
    task.parse().forEach(units::add);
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
    try (PrintWriter out =
        new PrintWriter(
            new BufferedWriter(Files.newBufferedWriter(Path.of(args[1]), StandardCharsets.UTF_8)))) {
      CorpusBindings bindings =
          new CorpusBindings(
              out, Trees.instance(task).getSourcePositions(), Types.instance(task.getContext()));
      for (CompilationUnitTree unit : units) {
        String in = unit.getPackageName() == null ? "" : unit.getPackageName() + ".";
        for (Tree top : unit.getTypeDecls()) {
          if (top instanceof ClassTree type && !bindings.tops.add(in + type.getSimpleName())) {
            bindings.twice.add(in + type.getSimpleName());
          }
        }
        bindings.new Unit(unit, root).scan(unit, null);
      }
      bindings.write();
      System.err.println(
          "javac: " + units.size() + " files, " + bindings.ids.size() + " declarations, "
              + bindings.uses.size() + " uses; stopped and went on " + stops + " times");
    }
  }

  private void write() {
    uses.forEach(
        (place, symbol) -> {
          Integer id = symbol == null ? null : declared(symbol);
          if (symbol == null || isTwice(symbol)) {
            out.println("unbound\t" + place);
          } else if (id == null) {
            out.println("outside\t" + place);
          } else {
            out.println("use\t" + id + "\t" + place);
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
    // Last: the reader numbers the files as it meets them, and its samples follow the numbers.
    read.forEach(file -> out.println("file\t" + file));
    for (Symbol[] pair : overrides) {
      Integer from = ids.get(pair[0]);
      Integer to = ids.get(pair[1]);
      if (from != null && to != null) {
        out.println("overrides\t" + from + "\t" + to);
      }
    }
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
      if (method.params().isEmpty() && method.owner instanceof Symbol.ClassSymbol owner) {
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
        out.println(
            String.join("\t", "decl", String.valueOf(id), kind, owner.flatName(), name, path,
                String.valueOf(byteAt[found.start()])));
      }
    }

    /** A use at char `at` of what is written there as `name`; javac also puts trees it made up at such places. */
    private void use(Symbol symbol, String name, int at, boolean judged) {
      if (at < 0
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
      }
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
      declare(type.sym, "type", type.name.toString(), afterModifiers(type, type.mods));
      return super.visitClass(tree, unused);
    }

    @Override
    public Void visitMethod(MethodTree tree, Void unused) {
      JCTree.JCMethodDecl method = (JCTree.JCMethodDecl) tree;
      if (method.sym != null && (method.mods.flags & Flags.GENERATEDCONSTR) == 0) {
        Symbol.MethodSymbol symbol = method.sym;
        if (symbol.isConstructor()) {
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
      if (field.sym != null && field.sym.owner instanceof Symbol.ClassSymbol) {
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
      if (guessed(TreeInfo.symbol(called), call.args)) {
        if (called instanceof JCTree.JCIdent name) {
          use(null, name.name.toString(), start(name), false);
        } else if (called instanceof JCTree.JCFieldAccess select) {
          use(null, select.name.toString(), end(select) - select.name.length(), false);
        }
      }
      return super.visitMethodInvocation(tree, unused);
    }

    /** Whether javac took `called` among overloads with a type it does not know, an argument's or a
     * parameter's: any would do, and it takes one. */
    private boolean guessed(Symbol called, List<JCTree.JCExpression> arguments) {
      if (!(called instanceof Symbol.MethodSymbol method)
          || !(method.owner instanceof Symbol.ClassSymbol owner)) {
        return false;
      }
      boolean unknown =
          arguments.stream().anyMatch(a -> a.type == null || a.type.isErroneous());
      int overloads = 0;
      for (Type above : types.closure(owner.type)) {
        for (Symbol member : above.tsym.members().getSymbolsByName(method.name)) {
          if (member instanceof Symbol.MethodSymbol other
              && (other == method || !method.overrides(other, owner, types, false))) {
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

    @Override
    public Void visitIdentifier(IdentifierTree tree, Void unused) {
      JCTree.JCIdent name = (JCTree.JCIdent) tree;
      use(name.sym, name.name.toString(), start(name), true);
      return null;
    }

    @Override
    public Void visitMemberSelect(MemberSelectTree tree, Void unused) {
      JCTree.JCFieldAccess select = (JCTree.JCFieldAccess) tree;
      use(select.sym, select.name.toString(), end(select) - select.name.length(), true);
      return super.visitMemberSelect(tree, unused);
    }

    @Override
    public Void visitMemberReference(MemberReferenceTree tree, Void unused) {
      JCTree.JCMemberReference reference = (JCTree.JCMemberReference) tree;
      if (tree.getMode() == MemberReferenceTree.ReferenceMode.INVOKE) {
        String name = reference.name.toString();
        boolean judged = !guessed(reference.sym, List.of());
        use(reference.sym, name, end(reference) - name.length(), judged);
      } else {
        created(reference.expr, reference.sym, List.of());
      }
      return super.visitMemberReference(tree, unused);
    }

    /** An instance creation of the type `written`; an array's (`T[]::new`) names no constructor. */
    private void created(JCTree written, Symbol constructor, List<JCTree.JCExpression> arguments) {
      boolean judged = !guessed(constructor, arguments);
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
        use(constructor, name.name.toString(), start(name), judged);
      } else if (named instanceof JCTree.JCFieldAccess select) {
        use(constructor, select.name.toString(), end(select) - select.name.length(), judged);
      }
    }

    @Override
    public Void visitNewClass(NewClassTree tree, Void unused) {
      JCTree.JCNewClass creation = (JCTree.JCNewClass) tree;
      Symbol constructor = creation.constructor;
      if (creation.def != null) {
        constructor = bodyless(creation);
      }
      created(creation.clazz, constructor, creation.args);
      if (creation.def == null) {
        return super.visitNewClass(tree, unused);
      }
      scan(creation.encl, unused);
      scan(creation.clazz, unused);
      scan(creation.args, unused);
      for (JCTree member : creation.def.defs) {
        if (!TreeInfo.isConstructor(member)) {
          scan(member, unused);
        }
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
