// Windows SDK boundary. All resources are owned and used by the window thread.
#define NOMINMAX
#include <cstring>
#include <d3d11.h>
#include <d3dcompiler.h>
#include <dxgi1_6.h>
#include <new>
#include <unordered_map>
#include <windows.h>
#include <wrl/client.h>
using Microsoft::WRL::ComPtr;
#define TRY(expr)                                                              \
  do {                                                                         \
    HRESULT hr_ = (expr);                                                      \
    if (FAILED(hr_))                                                           \
      return hr_;                                                              \
  } while (0)
static const char shader[] = R"(
cbuffer Screen : register(b0) { float2 scale; float2 pad; }
struct Input {float2 pos:POSITION; float2 uv:TEXCOORD; float4 color:COLOR;};
struct V {float4 pos:SV_POSITION; float2 uv:TEXCOORD; float4 color:COLOR;};
V vs(Input i) {
 V o; o.pos=float4(i.pos*scale+float2(-1,1),0,1); o.uv=i.uv; o.color=i.color; return o;
}
Texture2D image:register(t0);
SamplerState filtering:register(s0);
float4 ps(V i):SV_TARGET {
 float4 t=image.Sample(filtering,i.uv);
 float3 gamma=lerp(t.rgb*12.92,1.055*pow(abs(t.rgb),1.0/2.4)-0.055,step(0.0031308,t.rgb));
 return float4(gamma,t.a)*i.color;
}
)";
struct Image {
  ComPtr<ID3D11Texture2D> texture;
  ComPtr<ID3D11ShaderResourceView> view;
  ComPtr<ID3D11UnorderedAccessView> stroke;
  UINT sampler = 0;
};
struct Device {
  ComPtr<ID3D11ComputeShader> cs;
  ComPtr<ID3D11Buffer> params;
  HRESULT setup_stroke(const void *code, size_t len) {
    // Palette and squared-distance edges are packed into 257 float4 slots each.
    // IEEE mode keeps the centreline projection consistent with the scalar
    // path.
    ComPtr<ID3DBlob> blob, error;
    if (len < 4 || memcmp(code, "DXBC", 4) != 0) {
      HRESULT hr =
          D3DCompile(code, len, nullptr, nullptr, nullptr, "main",
                     "cs_5_0", D3DCOMPILE_IEEE_STRICTNESS, 0, &blob, &error);
      if (FAILED(hr)) {
        if (error)
          fprintf(stderr, "%s", (const char *)error->GetBufferPointer());
        return hr;
      }
      code = blob->GetBufferPointer();
      len = blob->GetBufferSize();
    }
    TRY(gpu->CreateComputeShader(code, len, nullptr, &cs));
    D3D11_BUFFER_DESC b = {};
    b.ByteWidth = 16 * (1 + 257 + 512 + 257 + 1);
    b.Usage = D3D11_USAGE_DYNAMIC;
    b.BindFlags = D3D11_BIND_CONSTANT_BUFFER;
    b.CPUAccessFlags = D3D11_CPU_ACCESS_WRITE;
    TRY(gpu->CreateBuffer(&b, nullptr, &params));
    return S_OK;
  }

  ComPtr<ID3D11Device> gpu;
  ComPtr<ID3D11DeviceContext> ctx;
  ComPtr<IDXGISwapChain1> chain;
  ComPtr<ID3D11RenderTargetView> target;
  ComPtr<ID3D11Buffer> vertices, indices, uniform;
  ComPtr<ID3D11VertexShader> vs;
  ComPtr<ID3D11PixelShader> ps;
  ComPtr<ID3D11InputLayout> layout;
  ComPtr<ID3D11RasterizerState> raster;
  ComPtr<ID3D11BlendState> blend;
  ComPtr<ID3D11SamplerState> samplers[12];
  std::unordered_map<UINT64, Image> images;
  ComPtr<ID3D11Query> disjoint, start, end;
  bool waiting = false, timing = false;
  UINT width = 0, height = 0, flags = 0;
  HRESULT init(HWND hwnd, char *name) {
    ComPtr<IDXGIFactory2> factory;
    TRY(CreateDXGIFactory1(IID_PPV_ARGS(&factory)));
    ComPtr<IDXGIFactory6> f6;
    ComPtr<IDXGIAdapter1> adapter;
    if (SUCCEEDED(factory.As(&f6))) {
      f6->EnumAdapterByGpuPreference(0, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE,
                                     IID_PPV_ARGS(&adapter));
      BOOL tearing = FALSE;
      if (SUCCEEDED(f6->CheckFeatureSupport(DXGI_FEATURE_PRESENT_ALLOW_TEARING,
                                            &tearing, sizeof(tearing))) &&
          tearing)
        flags = DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING;
    }
    D3D_FEATURE_LEVEL level = D3D_FEATURE_LEVEL_11_0;
    TRY(D3D11CreateDevice(adapter.Get(),
                          adapter ? D3D_DRIVER_TYPE_UNKNOWN
                                  : D3D_DRIVER_TYPE_HARDWARE,
                          nullptr, D3D11_CREATE_DEVICE_BGRA_SUPPORT, &level, 1,
                          D3D11_SDK_VERSION, &gpu, nullptr, &ctx));
    ComPtr<IDXGIDevice1> dx;
    TRY(gpu.As(&dx));
    dx->SetMaximumFrameLatency(1);
    ComPtr<IDXGIAdapter> actual;
    TRY(dx->GetAdapter(&actual));
    DXGI_ADAPTER_DESC desc = {};
    TRY(actual->GetDesc(&desc));
    WideCharToMultiByte(CP_UTF8, 0, desc.Description, -1, name, 512, nullptr,
                        nullptr);
    DXGI_SWAP_CHAIN_DESC1 sc = {};
    sc.Format = DXGI_FORMAT_R8G8B8A8_UNORM;
    sc.SampleDesc.Count = 1;
    sc.BufferUsage = DXGI_USAGE_RENDER_TARGET_OUTPUT;
    sc.BufferCount = 2;
    sc.SwapEffect = DXGI_SWAP_EFFECT_FLIP_DISCARD;
    sc.Flags = flags;
    TRY(factory->CreateSwapChainForHwnd(gpu.Get(), hwnd, &sc, nullptr, nullptr,
                                        &chain));
    factory->MakeWindowAssociation(hwnd, DXGI_MWA_NO_ALT_ENTER);
    ComPtr<ID3DBlob> v, p;
    TRY(D3DCompile(shader, sizeof(shader) - 1, nullptr, nullptr, nullptr, "vs",
                   "vs_5_0", 0, 0, &v, nullptr));
    TRY(D3DCompile(shader, sizeof(shader) - 1, nullptr, nullptr, nullptr, "ps",
                   "ps_5_0", 0, 0, &p, nullptr));
    TRY(gpu->CreateVertexShader(v->GetBufferPointer(), v->GetBufferSize(),
                                nullptr, &vs));
    TRY(gpu->CreatePixelShader(p->GetBufferPointer(), p->GetBufferSize(),
                               nullptr, &ps));
    D3D11_INPUT_ELEMENT_DESC elems[] = {
        {"POSITION", 0, DXGI_FORMAT_R32G32_FLOAT, 0, 0,
         D3D11_INPUT_PER_VERTEX_DATA, 0},
        {"TEXCOORD", 0, DXGI_FORMAT_R32G32_FLOAT, 0, 8,
         D3D11_INPUT_PER_VERTEX_DATA, 0},
        {"COLOR", 0, DXGI_FORMAT_R8G8B8A8_UNORM, 0, 16,
         D3D11_INPUT_PER_VERTEX_DATA, 0}};
    TRY(gpu->CreateInputLayout(elems, 3, v->GetBufferPointer(),
                               v->GetBufferSize(), &layout));
    D3D11_BUFFER_DESC cb = {};
    cb.ByteWidth = 16;
    cb.BindFlags = D3D11_BIND_CONSTANT_BUFFER;
    TRY(gpu->CreateBuffer(&cb, nullptr, &uniform));
    D3D11_RASTERIZER_DESC rs = {};
    rs.FillMode = D3D11_FILL_SOLID;
    rs.CullMode = D3D11_CULL_NONE;
    rs.ScissorEnable = TRUE;
    rs.DepthClipEnable = TRUE;
    TRY(gpu->CreateRasterizerState(&rs, &raster));
    D3D11_BLEND_DESC bs = {};
    auto &b = bs.RenderTarget[0];
    b.BlendEnable = TRUE;
    b.SrcBlend = D3D11_BLEND_ONE;
    b.DestBlend = D3D11_BLEND_INV_SRC_ALPHA;
    b.SrcBlendAlpha = D3D11_BLEND_INV_DEST_ALPHA;
    b.DestBlendAlpha = D3D11_BLEND_ONE;
    b.BlendOp = b.BlendOpAlpha = D3D11_BLEND_OP_ADD;
    b.RenderTargetWriteMask = D3D11_COLOR_WRITE_ENABLE_ALL;
    TRY(gpu->CreateBlendState(&bs, &blend));
    for (UINT i = 0; i < 12; i++) {
      D3D11_SAMPLER_DESC s = {};
      s.Filter = static_cast<D3D11_FILTER>(
          ((i & 1) ? D3D11_FILTER_MIN_LINEAR_MAG_MIP_POINT : 0) |
          ((i & 2) ? D3D11_FILTER_MIN_POINT_MAG_LINEAR_MIP_POINT : 0));
      s.AddressU = s.AddressV = s.AddressW = i < 4 ? D3D11_TEXTURE_ADDRESS_CLAMP
                                             : i < 8
                                                 ? D3D11_TEXTURE_ADDRESS_WRAP
                                                 : D3D11_TEXTURE_ADDRESS_MIRROR;
      s.MaxAnisotropy = 1;
      s.ComparisonFunc = D3D11_COMPARISON_NEVER;
      TRY(gpu->CreateSamplerState(&s, &samplers[i]));
    }
    D3D11_QUERY_DESC q = {D3D11_QUERY_TIMESTAMP_DISJOINT, 0};
    gpu->CreateQuery(&q, &disjoint);
    q.Query = D3D11_QUERY_TIMESTAMP;
    gpu->CreateQuery(&q, &start);
    gpu->CreateQuery(&q, &end);
    return S_OK;
  }
  HRESULT upload(ComPtr<ID3D11Buffer> &buffer, UINT bind, const void *bytes,
                 UINT size) {
    D3D11_BUFFER_DESC desc = {};
    if (buffer)
      buffer->GetDesc(&desc);
    if (desc.ByteWidth < size) {
      desc.ByteWidth = size + (size >> 2);
      desc.BindFlags = bind;
      desc.Usage = D3D11_USAGE_DYNAMIC;
      desc.CPUAccessFlags = D3D11_CPU_ACCESS_WRITE;
      TRY(gpu->CreateBuffer(&desc, nullptr, buffer.ReleaseAndGetAddressOf()));
    }
    D3D11_MAPPED_SUBRESOURCE mapped = {};
    TRY(ctx->Map(buffer.Get(), 0, D3D11_MAP_WRITE_DISCARD, 0, &mapped));
    memcpy(mapped.pData, bytes, size);
    ctx->Unmap(buffer.Get(), 0);
    return S_OK;
  }
};
extern "C" HRESULT r11_create(HWND hwnd, Device **out, char *name) noexcept {
  auto d = new (std::nothrow) Device;
  if (!d)
    return E_OUTOFMEMORY;
  HRESULT hr = d->init(hwnd, name);
  if (FAILED(hr)) {
    delete d;
    return hr;
  }
  *out = d;
  return S_OK;
}
extern "C" void r11_destroy(Device *d) { delete d; }
extern "C" void r11_free(Device *d, UINT64 id) { d->images.erase(id); }
extern "C" HRESULT r11_texture(Device *d, UINT64 id, UINT w, UINT h,
                               const void *rgba, UINT sampler, UINT partial,
                               UINT x, UINT y, UINT stroke) noexcept {
  if (!w || !h || w > 16384 || h > 16384 || sampler >= 12)
    return E_INVALIDARG;
  if (partial) {
    auto it = d->images.find(id);
    if (it == d->images.end())
      return E_INVALIDARG;
    auto &im = it->second;
    D3D11_TEXTURE2D_DESC desc;
    im.texture->GetDesc(&desc);
    if (x > desc.Width || y > desc.Height || w > desc.Width - x ||
        h > desc.Height - y)
      return E_INVALIDARG;
    D3D11_BOX box = {x, y, 0, x + w, y + h, 1};
    d->ctx->UpdateSubresource(im.texture.Get(), 0, &box, rgba, w * 4, 0);
    im.sampler = sampler;
  } else {
    D3D11_TEXTURE2D_DESC desc = {};
    desc.Width = w;
    desc.Height = h;
    desc.Format = stroke ? DXGI_FORMAT_R8G8B8A8_TYPELESS
                         : DXGI_FORMAT_R8G8B8A8_UNORM_SRGB;
    desc.MipLevels = desc.ArraySize = desc.SampleDesc.Count = 1;
    desc.BindFlags = D3D11_BIND_SHADER_RESOURCE;
    if (stroke) desc.BindFlags |= D3D11_BIND_UNORDERED_ACCESS;
    Image image;
    image.sampler = sampler;
    D3D11_SUBRESOURCE_DATA data = {rgba, w * 4, 0};
    TRY(d->gpu->CreateTexture2D(&desc, &data, &image.texture));
    // Sample as sRGB, but write the original palette bytes without conversion.
    D3D11_SHADER_RESOURCE_VIEW_DESC srv = {};
    srv.Format = DXGI_FORMAT_R8G8B8A8_UNORM_SRGB;
    srv.ViewDimension = D3D11_SRV_DIMENSION_TEXTURE2D;
    srv.Texture2D.MipLevels = 1;
    TRY(d->gpu->CreateShaderResourceView(image.texture.Get(), &srv, &image.view));
    if (stroke) {
      D3D11_UNORDERED_ACCESS_VIEW_DESC view = {};
      view.Format = DXGI_FORMAT_R8G8B8A8_UNORM;
      view.ViewDimension = D3D11_UAV_DIMENSION_TEXTURE2D;
      TRY(d->gpu->CreateUnorderedAccessView(image.texture.Get(), &view,
                                              &image.stroke));
    }
    try {
      d->images.insert_or_assign(id, std::move(image));
    } catch (...) {
      return E_OUTOFMEMORY;
    }
  }
  return S_OK;
}
extern "C" HRESULT r11_begin(Device *d, UINT w, UINT h, float dpi,
                             const void *v, UINT vs, const void *i, UINT is,
                             UINT profile, double *ms) {
  auto ctx = d->ctx.Get();
  if (!d->target || w != d->width || h != d->height) {
    ctx->OMSetRenderTargets(0, nullptr, nullptr);
    d->target.Reset();
    TRY(d->chain->ResizeBuffers(0, w, h, DXGI_FORMAT_UNKNOWN, d->flags));
    ComPtr<ID3D11Texture2D> buffer;
    TRY(d->chain->GetBuffer(0, IID_PPV_ARGS(&buffer)));
    TRY(d->gpu->CreateRenderTargetView(buffer.Get(), nullptr, &d->target));
    d->width = w;
    d->height = h;
  }
  if (d->waiting) {
    D3D11_QUERY_DATA_TIMESTAMP_DISJOINT info = {};
    UINT64 t0 = 0, t1 = 0;
    if (ctx->GetData(d->disjoint.Get(), &info, sizeof(info),
                     D3D11_ASYNC_GETDATA_DONOTFLUSH) == S_OK &&
        ctx->GetData(d->start.Get(), &t0, sizeof(t0),
                     D3D11_ASYNC_GETDATA_DONOTFLUSH) == S_OK &&
        ctx->GetData(d->end.Get(), &t1, sizeof(t1),
                     D3D11_ASYNC_GETDATA_DONOTFLUSH) == S_OK) {
      if (!info.Disjoint && info.Frequency && t1 >= t0)
        *ms = 1000.0 * (t1 - t0) / info.Frequency;
      d->waiting = false;
    }
  }
  d->timing = profile && !d->waiting && d->disjoint && d->start && d->end;
  if (d->timing) {
    ctx->Begin(d->disjoint.Get());
    ctx->End(d->start.Get());
  }
  ctx->OMSetRenderTargets(1, d->target.GetAddressOf(), nullptr);
  float black[] = {0, 0, 0, 1};
  ctx->ClearRenderTargetView(d->target.Get(), black);
  if (!is || !vs)
    return S_OK;
  TRY(d->upload(d->vertices, D3D11_BIND_VERTEX_BUFFER, v, vs));
  TRY(d->upload(d->indices, D3D11_BIND_INDEX_BUFFER, i, is));
  UINT stride = 20, offset = 0;
  ctx->IASetVertexBuffers(0, 1, d->vertices.GetAddressOf(), &stride, &offset);
  ctx->IASetIndexBuffer(d->indices.Get(), DXGI_FORMAT_R32_UINT, 0);
  ctx->IASetInputLayout(d->layout.Get());
  ctx->IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
  float scale[] = {2 * dpi / w, -2 * dpi / h, 0, 0};
  ctx->UpdateSubresource(d->uniform.Get(), 0, nullptr, scale, 0, 0);
  ctx->VSSetConstantBuffers(0, 1, d->uniform.GetAddressOf());
  ctx->VSSetShader(d->vs.Get(), nullptr, 0);
  ctx->PSSetShader(d->ps.Get(), nullptr, 0);
  D3D11_VIEWPORT viewport = {0, 0, float(w), float(h), 0, 1};
  ctx->RSSetViewports(1, &viewport);
  ctx->RSSetState(d->raster.Get());
  ctx->OMSetBlendState(d->blend.Get(), nullptr, ~0u);
  return S_OK;
}
extern "C" HRESULT r11_draw(Device *d, UINT64 id, UINT start, UINT count,
                            INT base, const RECT *clip) {
  auto it = d->images.find(id);
  if (it == d->images.end())
    return E_INVALIDARG;
  auto &im = it->second;
  auto ctx = d->ctx.Get();
  ctx->RSSetScissorRects(1, clip);
  ctx->PSSetShaderResources(0, 1, im.view.GetAddressOf());
  ctx->PSSetSamplers(0, 1, d->samplers[im.sampler].GetAddressOf());
  ctx->DrawIndexed(count, start, base);
  return S_OK;
}
extern "C" HRESULT r11_present(Device *d, UINT vsync, unsigned char *pixels) {
  auto ctx = d->ctx.Get();
  if (d->timing) {
    ctx->End(d->end.Get());
    ctx->End(d->disjoint.Get());
    d->waiting = true;
  }
  if (pixels) {
    ComPtr<ID3D11Texture2D> src, dst;
    TRY(d->chain->GetBuffer(0, IID_PPV_ARGS(&src)));
    D3D11_TEXTURE2D_DESC desc;
    src->GetDesc(&desc);
    desc.Usage = D3D11_USAGE_STAGING;
    desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ;
    desc.BindFlags = desc.MiscFlags = 0;
    TRY(d->gpu->CreateTexture2D(&desc, nullptr, &dst));
    ctx->CopyResource(dst.Get(), src.Get());
    D3D11_MAPPED_SUBRESOURCE m;
    TRY(ctx->Map(dst.Get(), 0, D3D11_MAP_READ, 0, &m));
    for (UINT y = 0; y < d->height; y++)
      memcpy(pixels + size_t(y) * d->width * 4,
             static_cast<unsigned char *>(m.pData) + size_t(y) * m.RowPitch,
             d->width * 4);
    ctx->Unmap(dst.Get(), 0);
  }
  return d->chain->Present(
      vsync, (!vsync && d->flags) ? DXGI_PRESENT_ALLOW_TEARING : 0);
}

extern "C" HRESULT r11_prepare_strokes(Device *d, const void *code, size_t len) {
  return d->setup_stroke(code, len);
}
extern "C" HRESULT r11_stroke(Device *d, UINT64 id, UINT x, UINT y, UINT w,
                              UINT h, float factor, UINT count,
                              const float *seg, const void *palette,
                              const float *edges) {

  auto it = d->images.find(id);
  if (it == d->images.end() || !it->second.stroke || count > 256 || w > 512 || h > 512)
    return E_INVALIDARG;
  D3D11_TEXTURE2D_DESC desc;
  it->second.texture->GetDesc(&desc);
  if (x > desc.Width || y > desc.Height || w > desc.Width - x ||
      h > desc.Height - y)
    return E_INVALIDARG;
  auto c = d->ctx.Get();
  D3D11_MAPPED_SUBRESOURCE m = {};
  TRY(c->Map(d->params.Get(), 0, D3D11_MAP_WRITE_DISCARD, 0, &m));
  UINT dims[] = {count, w, h};
  auto bytes = (unsigned char *)m.pData;
  memcpy(bytes, dims, 12);
  memcpy(bytes + 12, &factor,
         4); // Offsets match the Setup constant buffer above.
  memcpy(bytes + 16, palette, 4100);
  if (count) memcpy(bytes + 16 * 258, seg, count * 32);
  memcpy(bytes + 16 * 770, edges, 4100);
  UINT origin[] = {x, y};
  memcpy(bytes + 16 * 1027, origin, sizeof(origin));
  c->Unmap(d->params.Get(), 0);
  c->CSSetShader(d->cs.Get(), nullptr, 0);
  c->CSSetConstantBuffers(0, 1, d->params.GetAddressOf());
  ID3D11ShaderResourceView *none = nullptr;
  c->PSSetShaderResources(0, 1, &none);
  c->CSSetUnorderedAccessViews(0, 1, it->second.stroke.GetAddressOf(), nullptr);
  c->Dispatch((w + 7) / 8, (h + 7) / 8, 1);
  ID3D11UnorderedAccessView *empty = nullptr;
  c->CSSetUnorderedAccessViews(0, 1, &empty, nullptr);
  return S_OK;
}
