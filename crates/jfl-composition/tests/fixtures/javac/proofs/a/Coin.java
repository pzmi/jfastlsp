package a;

import a.Metal;
import a.Shape;

public class Coin extends Metal implements Shape {
    public static final int SIDES = 2;
    protected static int minted;
    static int hidden;
    public int weight;

    public static int flip(int seed) {
        return seed % 2;
    }

    public static int flip(int seed, int times) {
        return flip(seed); // proves: flip
    }

    public static int toss(int seed) {
        return seed;
    }

    public static int toss(String seed) {
        return seed.length();
    }

    public static int stack(Coin... coins) {
        return coins.length;
    }

    public int worn() {
        return Coin.SIDES + Coin.minted; // proves: minted
    }

    public static class Side {
        public static final Coin OF = new Coin();

        public static int count() {
            return Coin.SIDES; // proves: SIDES
        }
    }
}
