package a;

public class Metal {
    public static final int DENSITY = 9;
    private static final int SECRET = 1;

    public static int melt() {
        return Metal.SECRET; // proves: SECRET
    }

    public static int cast(int moulds) {
        return moulds;
    }

    private static int smelt() {
        return Metal.melt() + smelt(); // proves: melt
    }
}
