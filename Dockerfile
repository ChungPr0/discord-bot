FROM eclipse-temurin:17-jre

WORKDIR /app

COPY app.jar /app/app.jar

RUN mkdir -p /app/data /app/logs /app/mytmp

ENTRYPOINT ["java", "-Xms64M", "-Xmx384M", "-Djava.io.tmpdir=/app/mytmp", "-Djava.net.preferIPv4Stack=true", "-jar", "app.jar"]