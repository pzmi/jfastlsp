package b;

import a.Coin;

/** Types by the name of an imported one. */
class Nested {
    static class Base {
        static class Coin {
            static int SIDES = 3;
        }
    }

    static class Heir extends Base {
        int f() {
            return Coin.SIDES; // proves: SIDES
        }

        static class Deep {
            int g() {
                return Coin.SIDES + 1; // proves: SIDES
            }
        }
    }

    int h() {
        return Coin.SIDES + 2; // proves: SIDES
    }

    class Outer {
        class In {
            static int depth = 1;
        }

        class Sub {
            int depth = 4;

            int i() {
                return In.depth + Outer.In.depth; // refuses: depth (behind a longer name)
            }

            int j() {
                return In.depth; // proves: depth
            }
        }
    }
}
