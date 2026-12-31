// What a class file can have that no other fixture's has: compiled by `just class-files`, and no source that a test reads.
package shapes;

import java.util.Comparator;
import java.util.List;
import java.util.function.Function;
import java.util.function.LongSupplier;

/** Members of every access, and constants that take two places of the pool. */
public abstract class Shapes<T extends Comparable<T>> implements Comparator<T>, java.io.Serializable {
    private static final long serialVersionUID = 1L;
    public static final long WIDE = 0x1_0000_0001L;
    static final double WIDER = 1.5e300;
    protected float half = 0.5f;
    private int count;
    @Deprecated public transient volatile String żółw = "żółw \uD83D\uDC22 \0";
    int $cash_ = 1;

    static {
        assert WIDE > 0;
    }

    protected Shapes() {}

    /** With a bridge, for the erasure is another. */
    @Override
    public int compare(T a, T b) {
        return a.compareTo(b) + count;
    }

    private void hidden() {}

    protected abstract <E extends Exception> void thrown(E e) throws E;

    native int outside();

    synchronized String text(int n, String... rest) {
        LongSupplier wide = () -> WIDE + n;
        Function<String, Integer> length = String::length;
        class Local {
            int inLocal() {
                return n;
            }
        }
        Object anonymous = new Object() {
            int inAnonymous() {
                return count;
            }
        };
        return switch (rest.length == 0 ? "" : rest[0]) {
            case "a" -> n + "a" + wide.getAsLong() + length.apply("b");
            case "b" -> anonymous.toString() + new Local().inLocal();
            default -> {
                hidden();
                yield "c";
            }
        };
    }

    /** Nested types of every access and kind. */
    public static class Open {
        static class Deep {
            int deep;
        }
    }

    protected class Inner {
        int inner = count;
    }

    class Beside {}

    private static final class Secret {
        private int secret;
    }

    private interface Whisper {
        void whisper();
    }

    public enum Colour implements Supplier {
        RED {
            @Override
            public String supply() {
                return "red";
            }
        },
        GREEN;

        @Override
        public String supply() {
            return name();
        }
    }

    public record Pair<A, B>(A first, List<B> second) {
        static int made;

        public Pair {
            made++;
        }
    }

    @java.lang.annotation.Retention(java.lang.annotation.RetentionPolicy.RUNTIME)
    public @interface Tag {
        String[] value() default {};

        int level() default 1;

        int MOST = 9;
    }
}

/** An interface with a body for each kind of method that may have one. */
@Shapes.Tag({"a", "b"})
sealed interface Supplier permits Shapes.Colour, Kept {
    int CONSTANT = 7;

    String supply();

    default String twice() {
        return once() + once();
    }

    private String once() {
        return supply();
    }

    static Supplier none() {
        return null;
    }

    interface Within {}
}

non-sealed class Kept implements Supplier {
    @Override
    public String supply() {
        return "kept";
    }
}

/** Two interfaces above, a superclass with arguments, and no member. */
abstract class Last extends Shapes<String> implements Runnable, Cloneable {}
