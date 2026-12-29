// The oracle of what a syntax error takes from the answers (PREC-20): whether the running JDK's javac parses each of
// the files that `broken.rs` wrote. It parses alone: what is wrong with a name or a type is not asked. Run by
// `just broken-programs`.
//
// Usage: java SyntaxErrors.java DIRECTORY OUT.tsv
//
// DIRECTORY: files `SEED.java`. Output (tab-separated, by seed):
//   SEED  FNV1A64  taken | the code of the first error

import com.sun.source.util.JavacTask;
import java.io.IOException;
import java.io.StringWriter;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.stream.Stream;
import javax.tools.Diagnostic;
import javax.tools.JavaCompiler;
import javax.tools.JavaFileObject;
import javax.tools.SimpleJavaFileObject;
import javax.tools.ToolProvider;

public final class SyntaxErrors {
  private SyntaxErrors() {}

  public static void main(String[] args) throws IOException {
    List<Path> files;
    try (Stream<Path> all = Files.list(Path.of(args[0]))) {
      files = all.sorted(Comparator.comparingLong(SyntaxErrors::seed)).toList();
    }
    StringBuilder out = new StringBuilder();
    for (Path file : files) {
      byte[] bytes = Files.readAllBytes(file);
      String verdict = verdict(new String(bytes, StandardCharsets.UTF_8));
      out.append("%d\t%016x\t%s\n".formatted(seed(file), fnv1a64(bytes), verdict));
    }
    Files.writeString(Path.of(args[1]), out);
  }

  private static long seed(Path file) {
    return Long.parseLong(file.getFileName().toString().replace(".java", ""));
  }

  private static String verdict(String text) throws IOException {
    JavaCompiler javac = ToolProvider.getSystemJavaCompiler();
    JavaFileObject source =
        new SimpleJavaFileObject(URI.create("string:///p/B.java"), JavaFileObject.Kind.SOURCE) {
          @Override
          public CharSequence getCharContent(boolean ignoreEncodingErrors) {
            return text;
          }
        };
    List<String> errors = new ArrayList<>();
    JavacTask task =
        (JavacTask)
            javac.getTask(
                new StringWriter(),
                null,
                d -> {
                  if (d.getKind() == Diagnostic.Kind.ERROR) {
                    errors.add(d.getCode());
                  }
                },
                List.of("-proc:none"),
                null,
                List.of(source));
    task.parse();
    return errors.isEmpty() ? "taken" : errors.get(0);
  }

  private static long fnv1a64(byte[] bytes) {
    long hash = 0xcbf29ce484222325L;
    for (byte b : bytes) {
      hash = (hash ^ (b & 0xff)) * 0x100000001b3L;
    }
    return hash;
  }
}
