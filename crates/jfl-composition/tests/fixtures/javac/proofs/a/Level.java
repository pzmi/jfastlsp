package a;

/** Its own `lift` is its package's, and `b.ReceiverMembers.Step` is below it in another (JLS 8.4.8). */
public class Level extends Ground {
    int lift(int load) {
        return 4;
    }

    private int haul(int load) {
        return 5;
    }

    protected int hold(int load) {
        return 6;
    }

    int inside(Level level) {
        return level.lift(1); // refuses: lift (its own, and the one above takes one argument too)
    }

    int outside(b.ReceiverMembers.Step step) {
        return step.lift(2); // refuses: lift (its type is behind a package's name)
    }
}
