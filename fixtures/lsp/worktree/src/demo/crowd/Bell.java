package demo.crowd;

public class Bell {
    public void ring() {}

    void again(Mystery m) {
        m.ring();
        ring();
    }
}
