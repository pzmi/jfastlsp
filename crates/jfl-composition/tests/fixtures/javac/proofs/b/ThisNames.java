package b;

import java.util.function.IntSupplier;

/** Members behind `this`, whatever a variable is called (JLS 15.11.1, 15.12.1). */
class ThisNames {
    static class Up {
        int above = 1;
        private int hidden = 2;
    }

    static class Plain extends Up {
        int size;
        int hidden;

        Plain(int size) {
            this.size // proves: size
                    = size;
            size++; // refuses: size (the parameter)
        }

        void set(int above) {
            this.above = above + 0; // refuses: above (the last is the parameter)
        }

        void inherit(int above) {
            this.above++; // proves: above
        }

        void own(int hidden) {
            this.hidden++; // proves: hidden
        }

        int size() {
            return 1;
        }

        int call(int size) {
            int call = size;
            return call + this.size(); // proves: size
        }

        int pattern(Object o) {
            return o instanceof Integer size ? size : this.size + 1; // proves: size
        }

        IntSupplier lambda(int size) {
            return () -> this.size + 2; // refuses: size (in a lambda)
        }

        Object anonymous(int size) {
            return new Object() {
                int size = 3;

                int f() {
                    return this.size + 3; // refuses: size (another object's)
                }
            };
        }

        int localClass(int size) {
            class Local {
                int size = 4;

                int f() {
                    return this.size + 4; // refuses: size (another object's)
                }
            }
            return new Local().f();
        }
    }

    static class Library extends java.util.AbstractList<String> {
        int size;

        @Override
        public String get(int modCount) {
            this.modCount++; // refuses: modCount (outside the view)
            return "";
        }

        void set(int size) {
            this.size++; // proves: size
        }

        @Override
        public int size() {
            return 0;
        }

        int calls(int size) {
            return this.size(); // refuses: size (the class above may have another)
        }
    }
}
