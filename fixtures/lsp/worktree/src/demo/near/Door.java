package demo.near;

public class Door {
    public void knock() {}

    void again(Mystery m) {
        m.knock();
        knock();
    }
}
