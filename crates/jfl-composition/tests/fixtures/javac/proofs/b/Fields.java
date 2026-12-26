package b;

import a.Coin;

/** Fields by the name of a type, declared, inherited, and of a type around. */
class Fields {
    static class Purse {
        int SIDES = 5;
    }

    static class Declared {
        Purse Coin = new Purse();

        int f() {
            return Coin.SIDES; // proves: SIDES
        }

        class Within {
            int g() {
                return Coin.SIDES + 1; // proves: SIDES
            }
        }
    }

    static class Heir extends Declared {
        int h() {
            return Coin.SIDES + 2; // proves: SIDES
        }
    }

    static class Library extends java.util.ArrayList<String> {
        int i() {
            return Coin.SIDES + 3; // refuses: SIDES (the class above may have a field, or a type)
        }
    }

    static class Hiding {
        private Purse Coin = new Purse();
    }

    static class NoHeir extends Hiding {
        int j() {
            return Coin.SIDES + 4; // proves: SIDES
        }
    }
}
