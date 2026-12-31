package demo.broken;

public class Till extends Drawer {
    void open(int coins) {
        if (coins > 0) {
            add(coins);
        }

    void add(int coins) { }

    void close() {
        add(1);
    }
}
