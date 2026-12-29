package conv;
import org.gradle.api.*; import java.util.Properties; import java.io.Reader; import java.io.FileReader; import java.io.IOException;
public class Conv implements Plugin<Project> { public void apply(Project p) {
 p.getPluginManager().apply("java-library"); Properties q=new Properties();
 try (Reader r=new FileReader(p.getRootProject().file("versions.properties"))) { q.load(r); } catch (IOException e) { throw new RuntimeException(e); }
 p.getDependencies().add("implementation","com.made:pinned:"+q.getProperty("pinned")); } }
