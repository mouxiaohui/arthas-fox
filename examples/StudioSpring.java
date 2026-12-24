package demo;
import org.springframework.context.support.GenericApplicationContext;
/**
 * 本机 Spring 调用测试。
 * @author 牟唤增
 * @date 2026-12-24
 */
public class StudioSpring {
    private static final GenericApplicationContext context = new GenericApplicationContext();
    /**
     * 注册测试 Bean 并阻塞运行。
     * @param args 无参数
     * @throws InterruptedException 线程中断时
     */
    public static void main(String[] args) throws InterruptedException {
        context.registerBean("studioDemo", StudioDemo.class);
        context.refresh();
        System.out.println(context.getBean("studioDemo"));
        Thread.sleep(Long.MAX_VALUE);
    }
}
