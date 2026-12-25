package b;

/** Fields by the names of the types around, where only a type can be meant (JLS 6.5.1). */
class Within {
    static Within Within;
    Within Middle;
    Within Inner;

    class Middle {
        Within Inner;

        class Inner {
            Object f() {
                return Within.Middle.this; // refuses: Within (a type, not the field)
            }

            Object h() {
                return Within.Middle.Inner.this.i(); // refuses: Within (a type, not the field)
            }

            Object i() {
                return Within.Middle; // proves: Within
            }
        }
    }
}

/** No field has the outermost type's name, so the names behind it are asked for as its members. */
class Around {
    static Within Middle;

    static class Middle {
        static Within Inner;

        class Inner {
            class Least {
                Object f() {
                    return Around.Middle.Inner.this; // refuses: Middle (a type, not the field)
                }

                Object g() {
                    return Around.Middle.Inner.Least.this; // refuses: Middle (a type, not the field)
                }

                Object h() {
                    return Around.Middle; // proves: Middle
                }
            }
        }
    }
}
