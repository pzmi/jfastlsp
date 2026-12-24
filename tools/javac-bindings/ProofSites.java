// The oracle of the differential of what is proved in random programs (PREC-03): attributes each program
// of the file `proof_generator.rs` wrote with the running JDK's javac, and writes what each name binds to.
// Run by `just proof-programs`.
//
// Usage: java ProofSites PROGRAMS OUT.tsv
//
// PROGRAMS: each file after a line `=== SEED PATH`, ASCII, a declaration or a method to a line. A line that
// javac refuses is left out of its program (made empty) and the rest attributed again; a program that is
// still refused after ROUNDS of that is left out whole, and so is one that javac itself fails on.
//
// Output (tab-separated, by seed):
//   program  SEED  FNV1A64                 the digest of the program's text, before a line is left out
//   drop     SEED  PATH  LINE,LINE...      the lines left out, from 1
//   sites    SEED  PATH  AT:PATH:LINE ...  each name at offset AT that is bound to a declaration of the
//                                          program's: its file, and the line its tree begins on

import com.sun.source.tree.CompilationUnitTree;
import com.sun.source.tree.IdentifierTree;
import com.sun.source.tree.MemberSelectTree;
import com.sun.source.tree.Tree;
import com.sun.source.util.JavacTask;
import com.sun.source.util.TreePath;
import com.sun.source.util.TreePathScanner;
import com.sun.source.util.Trees;
import java.io.BufferedReader;
import java.io.IOException;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.TreeSet;
import java.util.stream.Collectors;
import javax.lang.model.element.Element;
import javax.tools.Diagnostic;
import javax.tools.DiagnosticCollector;
import javax.tools.JavaCompiler;
import javax.tools.JavaFileObject;
import javax.tools.SimpleJavaFileObject;
import javax.tools.StandardJavaFileManager;
import javax.tools.ToolProvider;

public final class ProofSites {
  private static final JavaCompiler JAVAC = ToolProvider.getSystemJavaCompiler();

  /** One for every program: opening the JDK's classes takes longer than a program. */
  private static final StandardJavaFileManager FILES =
      JAVAC.getStandardFileManager(d -> {}, null, StandardCharsets.UTF_8);

  /** How often lines are left out of a program before it is given up. */
  private static final int ROUNDS = 12;

  private ProofSites() {}

  /** A file of a program. */
  private static final class Source extends SimpleJavaFileObject {
    final String path;
    final List<String> lines;
    final TreeSet<Integer> dropped = new TreeSet<>();

    Source(String path) {
      super(URI.create("string:///" + path.substring(path.indexOf('/') + 1)), Kind.SOURCE);
      this.path = path;
      this.lines = new ArrayList<>();
    }

    String text() {
      return lines.stream().map(line -> line + "\n").collect(Collectors.joining());
    }

    @Override
    public CharSequence getCharContent(boolean ignoreEncodingErrors) {
      return text();
    }
  }

  public static void main(String[] args) throws IOException {
    if (args.length != 2) {
      System.err.println("usage: ProofSites PROGRAMS OUT.tsv");
      System.exit(2);
    }
    StringBuilder out = new StringBuilder();
    try (BufferedReader in = Files.newBufferedReader(Path.of(args[0]))) {
      String seed = null;
      Source file = null;
      Map<String, Source> files = new LinkedHashMap<>();
      for (String line = in.readLine(); ; line = in.readLine()) {
        String[] head = line != null && line.startsWith("=== ") ? line.split(" ") : null;
        if (line == null || head != null && !head[1].equals(seed)) {
          if (seed != null) {
            program(seed, files, out);
          }
          files = new LinkedHashMap<>();
        }
        if (line == null) {
          break;
        }
        if (head != null) {
          seed = head[1];
          file = new Source(head[2]);
          files.put(file.path, file);
        } else {
          file.lines.add(line);
        }
      }
    }
    Files.writeString(Path.of(args[1]), out);
  }

  private static void program(String seed, Map<String, Source> files, StringBuilder out)
      throws IOException {
    long digest = 0xcbf29ce484222325L;
    for (Source file : files.values()) {
      for (byte b : (file.path + "\n" + file.text()).getBytes(StandardCharsets.US_ASCII)) {
        digest = (digest ^ (b & 0xff)) * 0x100000001b3L;
      }
    }
    for (int round = 0; round < ROUNDS; round++) {
      DiagnosticCollector<JavaFileObject> diagnostics = new DiagnosticCollector<>();
      List<String> options = List.of("-proc:none", "-Xlint:none", "-Xmaxerrs", "1000");
      JavacTask task =
          (JavacTask) JAVAC.getTask(null, FILES, diagnostics, options, null, files.values());
      List<CompilationUnitTree> units = new ArrayList<>();
      task.parse().forEach(units::add);
      try {
        task.analyze();
      } catch (RuntimeException e) {
        // Its own fault, which some programs that it refuses meet: it says nothing of them.
        System.err.println("program " + seed + " left out: " + e);
        return;
      }
      boolean refused = false;
      for (Diagnostic<? extends JavaFileObject> d : diagnostics.getDiagnostics()) {
        if (d.getKind() != Diagnostic.Kind.ERROR) {
          continue;
        }
        refused = true;
        if (d.getSource() instanceof Source at && d.getLineNumber() > 0) {
          int line = (int) d.getLineNumber();
          String text = at.lines.get(line - 1);
          // Only a line that is whole by itself: an import, a member.
          if (text.endsWith(";") && !text.startsWith("package") || text.endsWith("}") && text.contains("{")) {
            at.lines.set(line - 1, "");
            at.dropped.add(line);
          }
        }
      }
      if (!refused) {
        out.append(String.format("program\t%s\t%016x%n", seed, digest));
        write(seed, files, task, units, out);
        return;
      }
    }
  }

  /** The path of a unit's file in its program: javac hands back a wrapper of the file it was given. */
  private static String path(CompilationUnitTree unit) {
    String path = unit.getSourceFile().toUri().getPath().substring(1);
    return (path.startsWith("l/") ? "lib/" : "main/") + path;
  }

  private static void write(
      String seed,
      Map<String, Source> files,
      JavacTask task,
      List<CompilationUnitTree> units,
      StringBuilder out) {
    for (Source file : files.values()) {
      if (!file.dropped.isEmpty()) {
        String lines = file.dropped.stream().map(String::valueOf).collect(Collectors.joining(","));
        out.append(String.join("\t", "drop", seed, file.path, lines)).append('\n');
      }
    }
    Trees trees = Trees.instance(task);
    for (CompilationUnitTree unit : units) {
      TreeMap<Long, String> sites = new TreeMap<>();
      new TreePathScanner<Void, Void>() {
        @Override
        public Void visitIdentifier(IdentifierTree tree, Void unused) {
          bind(trees.getSourcePositions().getStartPosition(unit, tree));
          return super.visitIdentifier(tree, null);
        }

        @Override
        public Void visitMemberSelect(MemberSelectTree tree, Void unused) {
          long end = trees.getSourcePositions().getEndPosition(unit, tree);
          bind(end - tree.getIdentifier().length());
          return super.visitMemberSelect(tree, null);
        }

        private void bind(long at) {
          Element element = trees.getElement(getCurrentPath());
          TreePath declared = element == null ? null : trees.getPath(element);
          if (at < 0 || declared == null) {
            return;
          }
          CompilationUnitTree in = declared.getCompilationUnit();
          Tree tree = declared.getLeaf();
          long start = trees.getSourcePositions().getStartPosition(in, tree);
          long line = in.getLineMap().getLineNumber(start);
          sites.put(at, at + ":" + path(in) + ":" + line);
        }
      }.scan(unit, null);
      if (!sites.isEmpty()) {
        String path = path(unit);
        out.append(String.join("\t", "sites", seed, path, String.join(" ", sites.values())))
            .append('\n');
      }
    }
  }
}
