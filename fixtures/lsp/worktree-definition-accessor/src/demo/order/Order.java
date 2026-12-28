package demo.order;

import lombok.Getter;

@Getter
class Order {
    private int total;
    private int count;

    int getCount() { return count; }

    int sum(Order other) {
        return other.getTotal() + other.getCount();
    }
}
