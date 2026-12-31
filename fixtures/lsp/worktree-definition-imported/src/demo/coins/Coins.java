package demo.coins;

public class Coins {
    public static int two(int a) { return a; }
    public static int two(long a) { return 2; }
    public static int six() { return 0; }
    public static int six(int a) { return a; }
    public static int six(long a) { return 2; }
    public static int six(char a) { return 3; }
    public static int six(String a) { return 4; }
    public static int six(Coins a) { return 5; }
    int two(String a) { return 6; }
}
