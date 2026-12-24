package b;

import static a.Coin.DENSITY;
import static a.Coin.SIDES;
import static a.Coin.flip;
import static a.Coin.melt;
import static a.Coin.toss;
import static a.Names.*;
import static a.Names.instance;
import static a.Shape.unit;
import static a.Suit.HEARTS;
import static a.Vault.open;
import static java.lang.Math.max;

import a.Suit;

class Statics {
    int plain() {
        int a = SIDES; // proves: SIDES
        int b = DENSITY; // proves: DENSITY
        int c = flip(1); // proves: flip
        int d = flip(1, 2); // proves: flip
        int e = melt(); // proves: melt
        int f = unit(); // proves: unit
        Suit g = HEARTS; // proves: HEARTS
        int h = instance(1, 2); // proves: instance
        int i = toss(1); // refuses: toss (two take one argument)
        int j = open(1); // refuses: open (the class above may have one)
        int k = max(1, 2); // refuses: max (outside the view)
        int l = only(1); // refuses: only (imported on demand)
        return own; // refuses: own (imported on demand)
    }

    int label(Suit s) {
        switch (s) {
            case HEARTS: // refuses: HEARTS (a constant of the selector's type)
                return 1;
            default:
                return 0;
        }
    }

    int local(int SIDES) {
        return SIDES + 1; // refuses: SIDES (a parameter)
    }

    static class Own {
        static int SIDES = 4;

        static int flip(int seed, int times, int more) {
            return seed;
        }

        static int melt() {
            return SIDES + 2; // proves: SIDES
        }

        int f() {
            return melt() + 1; // proves: melt
        }

        int g() {
            return flip(1, 2, 3); // proves: flip
        }
    }

    static class Below extends Own {
        int h() {
            return melt() + 3; // proves: melt
        }

        class Within {
            int i() {
                return SIDES + 4; // proves: SIDES
            }
        }
    }

    static class Library extends java.util.ArrayList<String> {
        int j() {
            return flip(2) + 5; // refuses: flip (the class above may have one)
        }

        int k() {
            return SIDES + 6; // refuses: SIDES (the class above may have one)
        }
    }

    static class Hiding {
        private static int SIDES = 8;
    }

    static class NoHeir extends Hiding {
        int l() {
            return SIDES + 7; // proves: SIDES
        }
    }
}
