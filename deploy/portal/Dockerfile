FROM alpine:3.23
RUN apk add --no-cache ca-certificates curl && adduser -D -u 10001 portal
ARG TARGETARCH
COPY --chmod=755 ${TARGETARCH}/ws /usr/local/bin/ws
ENV HOME=/home/portal
USER portal
WORKDIR /home/portal
EXPOSE 7321
ENTRYPOINT ["ws", "portal"]
CMD ["process", "serve"]
