package a;

public interface Shape {
    int EDGES = 1;

    static int unit() {
        return EDGES; // proves: EDGES
    }

    default int around() {
        return Shape.unit() + Shape.EDGES; // proves: unit
    }
}
