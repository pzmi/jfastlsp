// Which class files the JDK finds in archives (REL-03): the oracle of how jfl-adapter-classfile reads a JAR. It opens each with
// `jdk.zipfs`, as javac does with a class path, and with `JarFile`, as the JVM does. Run by `just class-files fuzz-jars`.
//
// Usage: java JarClasses CASES OUT.tsv      the archives of CASES, each after its length in four bytes
//
// Output, tab-separated: the archive's number, `javac` or `java`, and
//   refused ERROR          it opens no such archive
//   none                   it finds no class file
//   class NAME BYTES       a class file's name without `.class`, and its bytes in hexadecimal; `-` for one it cannot read
// A character of a name that is no visible one of ASCII, and a backslash, is written `\` + `u` + four digits.

import java.io.DataInputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.FileSystem;
import java.nio.file.FileSystems;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HexFormat;
import java.util.List;
import java.util.TreeSet;
import java.util.jar.JarFile;
import java.util.stream.Stream;

final class JarClasses {
    private static final String SUFFIX = ".class";

    private JarClasses() {}

    @FunctionalInterface
    private interface Read<T> {
        T get() throws IOException;
    }

    public static void main(String[] args) throws IOException {
        Path jar = Files.createTempFile("jar-classes", ".jar");
        StringBuilder out = new StringBuilder();
        try (DataInputStream cases = new DataInputStream(Files.newInputStream(Path.of(args[0])))) {
            for (int at = 0; cases.available() > 0; at++) {
                Files.write(jar, cases.readNBytes(cases.readInt()));
                say(out, at + "\tjavac\t", () -> byJavac(jar));
                say(out, at + "\tjava\t", () -> byTheJvm(jar));
            }
        } finally {
            Files.delete(jar);
        }
        Files.writeString(Path.of(args[1]), out, StandardCharsets.UTF_8);
    }

    private static TreeSet<String> byJavac(Path jar) throws IOException {
        TreeSet<String> classes = new TreeSet<>();
        try (FileSystem files = FileSystems.newFileSystem(jar)) {
            for (Path root : files.getRootDirectories()) {
                List<Path> all;
                try (Stream<Path> walk = Files.walk(root)) {
                    all = walk.filter(file -> file.toString().endsWith(SUFFIX) && !Files.isDirectory(file)).toList();
                }
                for (Path file : all) {
                    classes.add(line(file.toString().substring(1), () -> Files.readAllBytes(file)));
                }
            }
        }
        return classes;
    }

    private static TreeSet<String> byTheJvm(Path jar) throws IOException {
        TreeSet<String> classes = new TreeSet<>();
        try (JarFile file = new JarFile(jar.toFile())) {
            for (var entry : file.stream().filter(e -> e.getName().endsWith(SUFFIX)).toList()) {
                // By its name, as a class loader asks.
                var found = file.getEntry(entry.getName());
                classes.add(line(entry.getName(), () -> file.getInputStream(found).readAllBytes()));
            }
        }
        return classes;
    }

    private static String line(String name, Read<byte[]> read) {
        String bytes;
        try {
            bytes = HexFormat.of().formatHex(read.get());
        } catch (IOException | RuntimeException e) {
            bytes = "-";
        }
        return "class\t" + plain(name.substring(0, name.length() - SUFFIX.length())) + "\t" + bytes;
    }

    private static void say(StringBuilder out, String before, Read<TreeSet<String>> read) {
        TreeSet<String> lines;
        try {
            lines = read.get();
        } catch (IOException | RuntimeException e) {
            lines = new TreeSet<>(List.of("refused\t" + e.getClass().getSimpleName()));
        }
        for (String line : lines.isEmpty() ? List.of("none") : lines) {
            out.append(before).append(line).append('\n');
        }
    }

    private static String plain(String name) {
        StringBuilder out = new StringBuilder();
        for (char c : name.toCharArray()) {
            out.append(c > ' ' && c <= '~' && c != '\\' ? String.valueOf(c) : String.format("\\u%04x", (int) c));
        }
        return out.toString();
    }
}
