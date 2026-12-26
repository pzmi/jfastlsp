package demo.held;

class Held {
    static class Latch {
        void lift() {}
    }

    Latch latch = new Latch();

    void run(Object other) {
        latch.lift();
        this.latch.lift();
        new Latch().lift();
        ((Latch) other).lift();
        var made = new Latch();
        made.lift();
        latch().lift();
    }

    Latch latch() { return latch; }
}
