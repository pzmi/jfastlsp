package demo.likely;

class Till {
    Basket one = new Basket(3);
    Basket two = new Basket("two", 3);

    void tip(int a) {}
    void tip(long a) {}

    void ring(int a) {}
    void ring(long a) {}
    void ring(short a) {}
    void ring(byte a) {}
    void ring(char a) {}
    void ring(float a) {}

    void all(Till other) {
        tip(1);
        ring(1);
        other.tip(1);
        all(other);
    }
}
