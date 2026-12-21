package demo.shape;

public class Circle implements Shape {
    public int area() { return 3; }

    record Unit(int side) {}
}
