package a;

public class Coin {
    public static final int SIDES = 2;

    public static int flip(int seed) {
        return seed % 2;
    }

    public static class Side {}
}
