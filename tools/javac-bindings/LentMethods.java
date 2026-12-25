// The oracle of the differential of what a subtype lends (IDX-53): compiles each program of the file
// `lent_generator.rs` wrote with the running JDK's javac, loads the classes without running them, and
// writes what the reflection of each class says. Run by `just lent-programs`.
//
// Usage: java LentMethods PROGRAMS OUT.tsv WORK_DIR
//
// PROGRAMS: each file after a line `=== SEED PATH`. A program's files under `test/` are not compiled;
// a class of a file under `lib/` is a library's, as the JDK's are, and one under `gen/` the program's. Those under `main/java/` are
// compiled first, as a patch of `java.base`, and such a program's classes are read by a JVM of its own
// that has the patch (`java LentMethods --facts CLASSES PATCH LIBRARY...`).
//
// Output (tab-separated, by seed, a method written CLASS#NAME/PARAMETERS, CLASS a binary name):
//   program  SEED  FNV1A64            a program that compiles, and the digest of its text
//   lent     SEED  METHOD             a class or a bound has the program's METHOD as a member and is
//                                     below a library's type that declares it: a call through that type
//                                     is a use of METHOD that writes no name in the program
//   impl     SEED  METHOD  METHOD     a class below the first one's has the second as that member
// Two methods are the same member when their names and erased parameters are the same, or when one's
// parameter is a type variable; a pair that has both readings is left out.

import java.io.BufferedReader;
import java.io.IOException;
import java.io.Writer;
import java.lang.reflect.GenericDeclaration;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.lang.reflect.ParameterizedType;
import java.lang.reflect.Type;
import java.lang.reflect.TypeVariable;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeSet;
import java.util.stream.Collectors;
import java.util.stream.Stream;
import javax.tools.Diagnostic;
import javax.tools.DiagnosticListener;
import javax.tools.JavaCompiler;
import javax.tools.JavaFileObject;
import javax.tools.StandardJavaFileManager;
import javax.tools.StandardLocation;
import javax.tools.ToolProvider;

public final class LentMethods {
  private static final JavaCompiler JAVAC = ToolProvider.getSystemJavaCompiler();

  /** One for every program: opening the JDK's classes takes longer than a program. */
  private static final StandardJavaFileManager FILES =
      JAVAC.getStandardFileManager(d -> {}, null, StandardCharsets.UTF_8);

  private LentMethods() {}

  public static void main(String[] args) throws Exception {
    if (args.length > 3 && args[0].equals("--facts")) {
      Set<String> library = Stream.of(args).skip(3).collect(Collectors.toSet());
      System.out.print(String.join("", facts(Path.of(args[1]), Path.of(args[2]), library)));
      return;
    }
    if (args.length != 3) {
      System.err.println("usage: LentMethods PROGRAMS OUT.tsv WORK_DIR");
      System.exit(2);
    }
    StringBuilder out = new StringBuilder();
    Path work = Path.of(args[2]);
    try (BufferedReader in = Files.newBufferedReader(Path.of(args[0]))) {
      String seed = null;
      String path = null;
      Map<String, StringBuilder> files = new LinkedHashMap<>();
      for (String line = in.readLine(); ; line = in.readLine()) {
        String[] head = line != null && line.startsWith("=== ") ? line.split(" ") : null;
        if (line == null || head != null && !head[1].equals(seed)) {
          if (seed != null) {
            program(seed, files, work, out);
          }
          files.clear();
        }
        if (line == null) {
          break;
        }
        if (head != null) {
          seed = head[1];
          path = head[2];
          files.put(path, new StringBuilder());
        } else {
          files.get(path).append(line).append('\n');
        }
      }
    }
    Files.writeString(Path.of(args[1]), out);
  }

  private static void program(
      String seed, Map<String, StringBuilder> files, Path work, StringBuilder out)
      throws Exception {
    Path root = work.resolve(seed);
    Path classes = root.resolve("classes");
    Files.createDirectories(classes);
    long digest = 0xcbf29ce484222325L;
    Set<String> library = new TreeSet<>();
    List<Path> sources = new ArrayList<>();
    List<Path> patch = new ArrayList<>();
    for (Map.Entry<String, StringBuilder> file : files.entrySet()) {
      String text = file.getValue().toString();
      for (byte b : (file.getKey() + "\n" + text).getBytes(StandardCharsets.UTF_8)) {
        digest = (digest ^ (b & 0xff)) * 0x100000001b3L;
      }
      if (file.getKey().startsWith("test/")) {
        continue;
      }
      if (file.getKey().startsWith("lib/")) {
        library.add(file.getKey().replaceAll("^lib/|\\.java$", "").replace('/', '.'));
      }
      Path at = root.resolve(file.getKey());
      Files.createDirectories(at.getParent());
      Files.writeString(at, text);
      (file.getKey().startsWith("main/java/") ? patch : sources).add(at);
    }
    Path patched = root.resolve("patch");
    boolean compiles;
    if (patch.isEmpty()) {
      compiles = compiles(FILES, sources, classes, null);
    } else {
      // A file manager keeps the patch it is given.
      try (StandardJavaFileManager manager =
          JAVAC.getStandardFileManager(d -> {}, null, StandardCharsets.UTF_8)) {
        Files.createDirectories(patched);
        compiles = compiles(manager, patch, patched, root.resolve("main"));
      }
      try (StandardJavaFileManager manager =
          JAVAC.getStandardFileManager(d -> {}, null, StandardCharsets.UTF_8)) {
        compiles = compiles && compiles(manager, sources, classes, patched);
      }
    }
    if (compiles) {
      out.append("program\t%s\t%016x%n".formatted(seed, digest));
      Set<String> facts =
          patch.isEmpty() ? facts(classes, null, library) : patched(classes, patched, library);
      facts.forEach(fact -> out.append(fact.formatted(seed)));
    }
    try (Stream<Path> all = Files.walk(root)) {
      for (Path path : all.sorted(Comparator.reverseOrder()).toList()) {
        Files.delete(path);
      }
    }
  }

  /** What the classes under {@code classes} say, and those of {@code patch} if this JVM has them. */
  private static Set<String> facts(Path classes, Path patch, Set<String> library)
      throws IOException, ClassNotFoundException {
    try (URLClassLoader loader = new URLClassLoader(new URL[] {classes.toUri().toURL()})) {
      Set<String> names = new TreeSet<>(names(classes));
      Set<String> ours = patch == null ? Set.of() : names(patch);
      names.addAll(ours);
      return new Facts(loader, library, ours).of(names);
    }
  }

  /** {@link #facts} from a JVM whose {@code java.base} has {@code patch}. */
  private static Set<String> patched(Path classes, Path patch, Set<String> library)
      throws IOException, InterruptedException {
    List<String> command =
        new ArrayList<>(
            List.of(
                Path.of(System.getProperty("java.home"), "bin", "java").toString(),
                "-Xmx256m",
                "--patch-module",
                "java.base=" + patch,
                "-cp",
                System.getProperty("java.class.path"),
                "LentMethods",
                "--facts",
                classes.toString(),
                patch.toString()));
    command.addAll(library);
    Process child =
        new ProcessBuilder(command).redirectError(ProcessBuilder.Redirect.DISCARD).start();
    Set<String> facts = new TreeSet<>();
    try (BufferedReader in = child.inputReader(StandardCharsets.UTF_8)) {
      in.lines().forEach(line -> facts.add(line + "\n"));
    }
    if (child.waitFor() != 0) {
      throw new IllegalStateException("the patched JVM failed for " + classes);
    }
    return facts;
  }

  /** The binary names of the classes under {@code classes}. */
  private static Set<String> names(Path classes) throws IOException {
    try (Stream<Path> files = Files.walk(classes)) {
      return files
          .filter(p -> p.toString().endsWith(".class"))
          .map(p -> classes.relativize(p).toString().replace('/', '.').replaceAll("\\.class$", ""))
          .collect(Collectors.toSet());
    }
  }

  /**
   * Whether javac has no error in {@code sources}, stopping at the first: after some cycles of
   * supertypes javac 21 goes on until it is out of memory.
   */
  private static boolean compiles(
      StandardJavaFileManager files, List<Path> sources, Path classes, Path patch)
      throws IOException {
    files.setLocationFromPaths(StandardLocation.CLASS_OUTPUT, List.of(classes));
    // javac reads its class path, which has the working directory by default.
    files.setLocationFromPaths(StandardLocation.CLASS_PATH, List.of());
    Iterable<? extends JavaFileObject> units = files.getJavaFileObjectsFromPaths(sources);
    List<String> options = new ArrayList<>(List.of("-nowarn", "-proc:none", "-implicit:none"));
    if (patch != null) {
      options.addAll(List.of("--patch-module", "java.base=" + patch));
    }
    boolean[] failed = {false};
    DiagnosticListener<JavaFileObject> stop =
        d -> {
          if (d.getKind() == Diagnostic.Kind.ERROR) {
            failed[0] = true;
            throw new IllegalStateException("the first error");
          }
        };
    try {
      return JAVAC.getTask(Writer.nullWriter(), files, stop, options, null, units).call();
    } catch (RuntimeException e) {
      if (failed[0]) {
        return false;
      }
      throw e;
    }
  }

  /** What one program's classes say; the facts have a place for the seed. */
  private record Facts(ClassLoader loader, Set<String> library, Set<String> patched) {
    Set<String> of(Set<String> names) throws ClassNotFoundException {
      List<Class<?>> all = new ArrayList<>();
      for (String name : names) {
        Class<?> c = Class.forName(name, false, loader);
        if (ours(c)) {
          all.add(c);
        }
      }
      Set<String> facts = new TreeSet<>();
      for (Class<?> c : all) {
        lent(List.of(c), facts);
        implementations(c, facts);
        bounds(c, facts);
        for (Method m : c.getDeclaredMethods()) {
          bounds(m, facts);
        }
      }
      return facts;
    }

    private boolean ours(Class<?> c) {
      return patched.contains(c.getName())
          || c.getClassLoader() == loader && !library.contains(c.getName().split("\\$")[0]);
    }

    private void bounds(GenericDeclaration of, Set<String> facts) {
      for (TypeVariable<?> variable : of.getTypeParameters()) {
        List<Class<?>> bounds = new ArrayList<>();
        for (Type bound : variable.getBounds()) {
          bounds.add((Class<?>) (bound instanceof ParameterizedType p ? p.getRawType() : bound));
        }
        if (possible(bounds)) {
          lent(bounds, facts);
        }
      }
    }

    /** Whether an object can be of all of {@code types}: of a final class, only if that is below the others. */
    private static boolean possible(List<Class<?>> types) {
      return types.stream()
          .filter(c -> Modifier.isFinal(c.getModifiers()))
          .allMatch(c -> types.stream().allMatch(other -> other.isAssignableFrom(c)));
    }

    /** The program's methods that a type below each of {@code types} lends to a library's. */
    private void lent(List<Class<?>> types, Set<String> facts) {
      Set<Class<?>> above = new LinkedHashSet<>();
      Set<Method> members = new LinkedHashSet<>();
      for (Class<?> type : types) {
        above(type, above);
        for (Method m : type.getMethods()) {
          if (ours(m.getDeclaringClass()) && !m.isSynthetic() && !fixed(m)) {
            members.add(m);
          }
        }
      }
      for (Class<?> type : above) {
        if (ours(type) || type == Object.class) {
          continue;
        }
        for (Method wanted : type.getDeclaredMethods()) {
          if (!fixed(wanted) && !Modifier.isFinal(wanted.getModifiers())) {
            for (Method m : same(wanted, members)) {
              facts.add("lent\t%s\t" + name(m) + "\n");
            }
          }
        }
      }
    }

    /** What {@code c}, a class, has as each method that a type above it declares. */
    private void implementations(Class<?> c, Set<String> facts) {
      if (c.isInterface()) {
        return;
      }
      Set<Class<?>> above = new LinkedHashSet<>();
      above(c, above);
      above.remove(c);
      Set<Method> members = new LinkedHashSet<>();
      for (Method m : c.getMethods()) {
        if (!m.isSynthetic() && !fixed(m) && !Modifier.isAbstract(m.getModifiers())) {
          members.add(m);
        }
      }
      for (Class<?> type : above) {
        if (!ours(type)) {
          continue;
        }
        for (Method target : type.getDeclaredMethods()) {
          if (target.isSynthetic() || fixed(target)) {
            continue;
          }
          for (Method m : same(target, members)) {
            if (!m.equals(target) && ours(m.getDeclaringClass()) && below(m, type, c)) {
              facts.add("impl\t%s\t" + name(target) + "\t" + name(m) + "\n");
            }
          }
        }
      }
    }

    /** Whether {@code m} is {@code c}'s member for {@code type}'s method: not one it overrides. */
    private static boolean below(Method m, Class<?> type, Class<?> c) {
      return !m.getDeclaringClass().isAssignableFrom(type)
          && (type.isInterface() || type.isAssignableFrom(m.getDeclaringClass()));
    }

    private static boolean fixed(Method m) {
      return Modifier.isStatic(m.getModifiers()) || !Modifier.isPublic(m.getModifiers());
    }

    private static void above(Class<?> c, Set<Class<?>> out) {
      if (c == null || !out.add(c)) {
        return;
      }
      above(c.getSuperclass(), out);
      for (Class<?> i : c.getInterfaces()) {
        above(i, out);
      }
    }

    /** The {@code members} that are the same member as {@code wanted}, when that has one reading. */
    private static List<Method> same(Method wanted, Set<Method> members) {
      List<Method> exact = new ArrayList<>();
      List<Method> generic = new ArrayList<>();
      for (Method m : members) {
        if (!m.getName().equals(wanted.getName())
            || m.getParameterCount() != wanted.getParameterCount()) {
          continue;
        }
        if (List.of(m.getParameterTypes()).equals(List.of(wanted.getParameterTypes()))) {
          exact.add(m);
        } else if (variable(m, wanted) || variable(wanted, m)) {
          generic.add(m);
        }
      }
      if (exact.isEmpty()) {
        return generic.size() == 1 ? generic : List.of();
      }
      return exact;
    }

    /** Whether a parameter of {@code m} is a type variable, which {@code other}'s may be. */
    private static boolean variable(Method m, Method other) {
      return Stream.of(m.getGenericParameterTypes()).anyMatch(t -> t instanceof TypeVariable)
          && Stream.of(other.getParameterTypes()).noneMatch(Class::isPrimitive);
    }

    private static String name(Method m) {
      return m.getDeclaringClass().getName() + "#" + m.getName() + "/" + m.getParameterCount();
    }
  }
}
