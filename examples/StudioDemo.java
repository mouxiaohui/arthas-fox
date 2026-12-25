package demo;

/**
 * 本地调试样例，仅回显请求，不访问外部业务系统。
 * @author 牟唤增
 * @date 2026-12-24
 */
public final class StudioDemo {
    private static final StudioDemo INSTANCE = new StudioDemo();

    /**
     * 回显物流单号。
     * @param number 物流单号
     * @return 模拟查询结果
     */
    public String track(String number) {
        return "Local / " + number;
    }

    /**
     * 测试多个参数。
     * @param a 第一个数
     * @param b 第二个数
     * @return 两数之和
     */
    public static int add(int a, int b) {
        return a + b;
    }

    /**
     * 按 Integer 逐项读取，验证多参数调用保留列表的元素类型和顺序。
     * @param pageNo 页码
     * @param categoryIds 类目编号
     * @return 页码及类目编号
     */
    public String getCategoryBrands(Integer pageNo, java.util.List<Integer> categoryIds) {
        StringBuilder result = new StringBuilder(pageNo.toString());
        for (Integer id : categoryIds) {
            result.append('/').append(id);
        }
        return result.toString();
    }

    /**
     * 回显请求，测试对象入参。
     * @param request 模拟请求
     * @return 原请求
     */
    public Request echo(Request request) { return request; }

    /**
     * 模拟请求体。
     * @author 牟唤增
     * @date 2026-12-24
     */
    public static class Request {
        public String logisticsNo;
    }

    /**
     * 保持测试 JVM 存活，按 Ctrl+C 退出。
     * @param args 不使用
     * @throws InterruptedException 睡眠被中断时抛出
     */
    public static void main(String[] args) throws InterruptedException {
        System.out.println(INSTANCE.track("ready"));
        INSTANCE.echo(new Request());
        Thread.sleep(Long.MAX_VALUE);
    }

    /**
     * 无参重载，模拟服务单筛选项入口。
     * @return 无参标记
     */
    public String options() { return "all"; }

    /**
     * 有参重载，模拟按平台筛选。
     * @param platform 平台编码
     * @return 平台标记
     */
    public String options(String platform) { return "platform/" + platform; }

    /**
     * 验证相同参数数量下按字符串类型分派。
     * @param value 字符串
     * @return 重载标记
     */
    public String pick(String value) { return "string/" + value; }

    /**
     * 验证相同参数数量下按整数类型分派。
     * @param value 整数
     * @return 重载标记
     */
    public String pick(Integer value) { return "integer/" + value; }

    private int calls;

    /**
     * 验证嵌套返回值、长整型和单次调用。
     * @return 包含本进程调用计数的示例对象
     */
    public java.util.Map<String, Object> report() {
        return java.util.Map.of("calls", ++calls, "success", true, "data",
                java.util.Map.of("list", java.util.List.of(
                        java.util.Map.of("id", 9007199254740993L, "name", "上海"),
                        java.util.Map.of("id", 2, "name", "北京"))));
    }

    /**
     * 验证空返回值的序列化。
     * @return 空值
     */
    public String emptyResult() { return null; }

    /**
     * 核对查看结果时是否重复调用了 report。
     * @return report 的累计调用次数
     */
    public int reportCalls() { return calls; }
}
