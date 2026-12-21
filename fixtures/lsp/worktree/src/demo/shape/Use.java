package demo.shape;

class Use {
    int sum(Shape s, Mystery m) {
        Shape square = new Shape() { public int area() { return 4; } };
        return s.area() + square.area() + m.area();
    }
}
