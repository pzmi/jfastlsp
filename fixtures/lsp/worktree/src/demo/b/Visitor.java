package demo.b;

import demo.near.Door;

class Visitor {
    void visit(Mystery m) {
        m.knock();
    }
}
