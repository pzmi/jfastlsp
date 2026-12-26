package b;

import java.lang.annotation.ElementType;
import java.lang.annotation.Target;
import java.util.function.BiFunction;
import java.util.function.Function;
import java.util.function.IntFunction;
import java.util.function.Supplier;

/** Every way to have a constructor run (JLS 15.9, 15.13, 8.8.7.1, 8.9.1): its references must have each (IDX-74). */
class Constructors {
    @Target(ElementType.TYPE_USE)
    @interface Of {}

    static class Top {
        Top(int one) {}

        <T> Top(T one, int two) {}

        Top(String one) {
            this(1);
        }

        static class Mid {
            Mid(int one) {}

            static Mid made(int one) {
                return new Mid(one);
            }

            static class Low {
                Low(int one) {}
            }

            static class Held<T> {
                Held(T one) {}

                static class Deep<T> {
                    Deep(T one) {}
                }
            }
        }

        class Inner {
            Inner(int one) {}

            class Within {
                Within(int one) {}
            }
        }
    }

    record Two(int one, int two) {
        Two(int one) {
            this(one, one);
        }
    }

    record Compact(int one) {
        Compact {}
    }

    record Plain(int one) {}

    static class None {}

    static class Empty {
        Empty() {}
    }

    enum Kind {
        ONE(1),
        TWO(2) {},
        THREE,
        FOUR();

        Kind(int one) {}

        Kind() {
            this(4);
        }
    }

    static class Below extends Top.Mid.Low {
        Below(int one) {
            super(one);
        }
    }

    static class BelowQualified extends b.Constructors.Top.Mid.Held<String> {
        BelowQualified() {
            super("");
        }
    }

    static class BelowInner extends Top.Inner {
        BelowInner(Top top) {
            top.super(1);
        }
    }

    static class BelowInnerOfAField extends Top.Inner.Within {
        Top.Inner inner;

        BelowInnerOfAField(BelowInnerOfAField other) {
            other.inner.super(1);
        }
    }

    static class ImplicitSuper extends Empty {
        ImplicitSuper() {}
    }

    static class ImplicitConstructor extends Empty {}

    void created(Top top, Top.Inner inner) {
        new Top(1);
        new Top("");
        new <String>Top("", 1);
        new @Of Top(1);
        new Top(1) {};
        new Top.Mid(1);
        new Top.@Of Mid(1);
        new Top.Mid.Low(1);
        new Constructors.Top.Mid.Low(1);
        new b.Constructors.Top.Mid.Low(1);
        new b.Constructors.Top.Mid.Low(1) {};
        new Top.Mid.Held<String>("");
        new Top.Mid.Held<>("");
        new Top.Mid.Held.Deep<String>("");
        new Top.Mid.Held.Deep<>("") {};
        top.new Inner(1);
        top.new Inner(1) {};
        new Top(1).new Inner(1);
        inner.new Within(1);
        top.new Inner(1).new Within(1);
        new Two(1);
        new Two(1, 2);
        new Compact(1);
        new Plain(1);
        new None();
        new Empty();
        Top.Mid.made(1);
    }

    void named() {
        IntFunction<Object> a = Top::new;
        IntFunction<Object> b = Top.Mid::new;
        IntFunction<Object> c = Top.Mid.Low::new;
        IntFunction<Object> d = Constructors.Top.Mid.Low::new;
        IntFunction<Object> e = b.Constructors.Top.Mid.Low::new;
        IntFunction<Object> f = b.Constructors.Top::new;
        IntFunction<Object> g = Top . /* between */ Mid . Low :: /* and */ new;
        IntFunction<Object> h = @Of Top::new;
        Function<String, Object> j = Top.Mid.Held<String>::new;
        Function<String, Object> k = Top.Mid.Held::new;
        Function<String, Object> l = Top.Mid.Held.Deep<String>::new;
        Function<String, Object> m = Top.Mid.Held.Deep::new;
        Function<String, Object> n = b.Constructors.Top.Mid.Held<String>::new;
        BiFunction<String, Integer, Object> o = Top::<String>new;
        BiFunction<String, Integer, Object> p = Constructors.Top::<String>new;
        BiFunction<Integer, Integer, Object> q = Two::new;
        BiFunction<Integer, Integer, Object> r = Constructors.Two::new;
        IntFunction<Object> s = Constructors.Compact::new;
        IntFunction<Object> t = Constructors.Plain::new;
        Supplier<Object> u = Constructors.Empty::new;
        Supplier<Object> v = Constructors.None::new;
        IntFunction<Object> w = Top.Mid[]::new;
        IntFunction<Object> x = Top.Mid.Low[][]::new;
        IntFunction<Object> y = Top.Mid::made;
        IntFunction<Object> z = Constructors.Top.Mid::made;
    }

    class Outer {
        Outer(int one) {}

        void inScope() {
            IntFunction<Object> a = Outer::new;
            IntFunction<Object> b = Constructors.Outer::new;
            Constructors.this.new Outer(1);
        }
    }
}
