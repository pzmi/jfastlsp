// What the JDK says of class files (REL-03): the oracle of jfl-adapter-classfile's reader. It loads each class without
// running it and writes its supertypes, its members and its member types as reflection has them. Run by `just class-files`.
//
// Usage: java ClassMembers JAR OUT.tsv            every class of JAR
//        java ClassMembers JAR CASES OUT.tsv      the class files of CASES, each after its length in four bytes; what one
//                                                 names is JAR's or the JDK's
//
// Output, tab-separated, sorted within a class: its name (or, of CASES, its number), a word and a name.
//   refused                the JVM does not load it, or not what it names (the name is the error's)
//   class                  the class's own name
//   supertype              the superclass or a superinterface; an interface has java/lang/Object, as its file does
//   method                 one that is not private, and no constructor
//   field, private-field   one that is not private, one that is
//   type, private-type     a member type; not of CASES, where the JVM reads them from the member's own file
// A character of a name that is no visible one of ASCII, and a backslash, is written \\uXXXX.

import java.io.DataInputStream;
import java.io.IOException;
import java.lang.reflect.Member;
import java.lang.reflect.Modifier;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.TreeSet;
import java.util.jar.JarFile;

final class ClassMembers {
    private static final String SUFFIX = ".class";

    private ClassMembers() {}

    /** The JAR's classes before the JDK's, each defined here, so that all of a package are of one loader. */
    private static final class Loader extends ClassLoader {
        private final Map<String, byte[]> classes;

        Loader(Map<String, byte[]> classes) {
            super(ClassLoader.getPlatformClassLoader());
            this.classes = classes;
        }

        Class<?> define(byte[] bytes) {
            return defineClass(null, bytes, 0, bytes.length);
        }

        @Override
        protected Class<?> loadClass(String name, boolean resolve) throws ClassNotFoundException {
            synchronized (getClassLoadingLock(name)) {
                Class<?> loaded = findLoadedClass(name);
                byte[] bytes = classes.get(name.replace('.', '/'));
                if (loaded == null && bytes != null) {
                    loaded = define(bytes);
                }
                return loaded == null ? super.loadClass(name, resolve) : loaded;
            }
        }
    }

    public static void main(String[] args) throws IOException, ClassNotFoundException {
        Map<String, byte[]> classes = new TreeMap<>();
        try (JarFile jar = new JarFile(args[0])) {
            for (var entry : jar.stream().filter(e -> e.getName().endsWith(SUFFIX)).toList()) {
                String name = entry.getName();
                name = name.substring(0, name.length() - SUFFIX.length());
                classes.put(name, jar.getInputStream(entry).readAllBytes());
            }
        }
        StringBuilder out = new StringBuilder();
        if (args.length == 2) {
            Loader loader = new Loader(classes);
            for (String name : classes.keySet()) {
                say(out, name, of(loader.loadClass(name.replace('/', '.')), true));
            }
        } else {
            try (DataInputStream cases = new DataInputStream(Files.newInputStream(Path.of(args[1])))) {
                for (int at = 0; cases.available() > 0; at++) {
                    byte[] bytes = cases.readNBytes(cases.readInt());
                    say(out, String.valueOf(at), loaded(new Loader(classes), bytes));
                }
            }
        }
        Files.writeString(Path.of(args[args.length - 1]), out, StandardCharsets.UTF_8);
    }

    private static TreeSet<String> loaded(Loader loader, byte[] bytes) {
        try {
            return of(loader.define(bytes), false);
        } catch (LinkageError | RuntimeException e) {
            // A class that it names is not there, or the class file is broken.
            return new TreeSet<>(List.of("refused\t" + e.getClass().getSimpleName()));
        }
    }

    private static TreeSet<String> of(Class<?> type, boolean types) {
        TreeSet<String> said = new TreeSet<>();
        said.add("class\t" + name(type));
        for (Class<?> above : type.getInterfaces()) {
            said.add("supertype\t" + name(above));
        }
        Class<?> superclass = type.isInterface() ? Object.class : type.getSuperclass();
        if (superclass != null) {
            said.add("supertype\t" + name(superclass));
        }
        for (Member method : type.getDeclaredMethods()) {
            if (!Modifier.isPrivate(method.getModifiers())) {
                said.add("method\t" + plain(method.getName()));
            }
        }
        for (Member field : type.getDeclaredFields()) {
            said.add(kept(field.getModifiers(), "field") + plain(field.getName()));
        }
        for (Class<?> member : types ? type.getDeclaredClasses() : new Class<?>[0]) {
            said.add(kept(member.getModifiers(), "type") + plain(member.getSimpleName()));
        }
        return said;
    }

    private static String kept(int modifiers, String what) {
        return (Modifier.isPrivate(modifiers) ? "private-" : "") + what + "\t";
    }

    private static String name(Class<?> type) {
        return plain(type.getName().replace('.', '/'));
    }

    private static String plain(String name) {
        StringBuilder out = new StringBuilder();
        for (char c : name.toCharArray()) {
            out.append(c > ' ' && c <= '~' && c != '\\' ? String.valueOf(c) : String.format("\\u%04x", (int) c));
        }
        return out.toString();
    }

    private static void say(StringBuilder out, String of, TreeSet<String> said) {
        for (String line : said) {
            out.append(of).append('\t').append(line).append('\n');
        }
    }
}
