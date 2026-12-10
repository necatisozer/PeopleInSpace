using PeopleInSpace.Core;
using CoreHttpMethod = PeopleInSpace.Core.HttpMethod;

namespace PeopleInSpace.Windows.WinUiApp;

/// <summary>
/// The HTTP transport the Rust core calls on Windows (WinHttp under .NET's HttpClient, as the
/// Kotlin/Native build used WinHttp). It only moves bytes: headers, the deadline, retries and
/// JSON decoding stay in the shared Rust code.
/// </summary>
internal sealed class HttpClientTransport(HttpClient client) : HttpTransport
{
    public async Task<HttpResponse> Send(HttpRequest request)
    {
        using var message = new HttpRequestMessage(ToNetMethod(request.Method), request.Url);
        foreach (var header in request.Headers)
        {
            message.Headers.TryAddWithoutValidation(header.Name, header.Value);
        }
        if (request.Body is { } body)
        {
            message.Content = new ByteArrayContent(body);
        }

        using var deadline = new CancellationTokenSource(TimeSpan.FromMilliseconds(request.TimeoutMs));
        try
        {
            using var response = await client.SendAsync(message, deadline.Token).ConfigureAwait(false);
            var bytes = await response.Content.ReadAsByteArrayAsync(deadline.Token).ConfigureAwait(false);
            var headers = response.Headers
                .Concat(response.Content.Headers)
                .SelectMany(header => header.Value.Select(value => new HttpHeader(header.Key, value)))
                .ToArray();
            return new HttpResponse((ushort)response.StatusCode, bytes, headers);
        }
        catch (Exception exception) when (exception is HttpRequestException or TaskCanceledException)
        {
            throw new CoreException.Network(exception.Message);
        }
    }

    private static System.Net.Http.HttpMethod ToNetMethod(CoreHttpMethod method) => method switch
    {
        CoreHttpMethod.Get => System.Net.Http.HttpMethod.Get,
        CoreHttpMethod.Post => System.Net.Http.HttpMethod.Post,
        CoreHttpMethod.Put => System.Net.Http.HttpMethod.Put,
        CoreHttpMethod.Delete => System.Net.Http.HttpMethod.Delete,
        _ => throw new ArgumentOutOfRangeException(nameof(method), method, null),
    };
}
