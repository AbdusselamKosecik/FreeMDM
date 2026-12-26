package com.freemdm.agent;

import java.io.IOException;
import java.net.InetAddress;
import java.net.Socket;
import java.security.GeneralSecurityException;

import javax.net.ssl.SSLContext;
import javax.net.ssl.SSLSocket;
import javax.net.ssl.SSLSocketFactory;

/** Android 4.4 supports TLS 1.2 but leaves it off; this turns it on. */
final class Tls12SocketFactory extends SSLSocketFactory {
    private final SSLSocketFactory base;

    private Tls12SocketFactory(SSLSocketFactory base) { this.base = base; }

    static SSLSocketFactory get() throws IOException {
        try {
            SSLContext context = SSLContext.getInstance("TLSv1.2");
            context.init(null, null, null);
            return new Tls12SocketFactory(context.getSocketFactory());
        } catch (GeneralSecurityException e) {
            throw new IOException(e);
        }
    }

    private static Socket enable(Socket s) {
        if (s instanceof SSLSocket) ((SSLSocket) s).setEnabledProtocols(new String[]{"TLSv1.2"});
        return s;
    }

    @Override public String[] getDefaultCipherSuites() { return base.getDefaultCipherSuites(); }

    @Override public String[] getSupportedCipherSuites() { return base.getSupportedCipherSuites(); }

    @Override public Socket createSocket() throws IOException { return enable(base.createSocket()); }

    @Override public Socket createSocket(Socket s, String host, int port, boolean close) throws IOException {
        return enable(base.createSocket(s, host, port, close));
    }

    @Override public Socket createSocket(String host, int port) throws IOException {
        return enable(base.createSocket(host, port));
    }

    @Override public Socket createSocket(String host, int port, InetAddress local, int localPort)
            throws IOException {
        return enable(base.createSocket(host, port, local, localPort));
    }

    @Override public Socket createSocket(InetAddress host, int port) throws IOException {
        return enable(base.createSocket(host, port));
    }

    @Override public Socket createSocket(InetAddress host, int port, InetAddress local, int localPort)
            throws IOException {
        return enable(base.createSocket(host, port, local, localPort));
    }
}
