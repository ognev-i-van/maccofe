import AppKit
import CoreGraphics
import ImageIO
import UniformTypeIdentifiers

let space = CGColorSpace(name: CGColorSpace.sRGB)!
func color(_ hex: UInt32, _ a: CGFloat = 1) -> CGColor {
    CGColor(srgbRed: CGFloat((hex >> 16) & 255)/255, green: CGFloat((hex >> 8) & 255)/255, blue: CGFloat(hex & 255)/255, alpha: a)
}
func point(_ x: CGFloat, _ y: CGFloat) -> CGPoint { CGPoint(x: x, y: y) }
func rect(_ x: CGFloat,_ y: CGFloat,_ w: CGFloat,_ h: CGFloat) -> CGRect { CGRect(x:x,y:y,width:w,height:h) }
func shape(_ build: (CGMutablePath) -> Void) -> CGPath { let p = CGMutablePath(); build(p); return p }
func fill(_ c: CGContext, _ p: CGPath, _ col: CGColor) { c.addPath(p); c.setFillColor(col); c.fillPath() }
func stroke(_ c: CGContext, _ p: CGPath, _ col: CGColor, _ width: CGFloat) {
    c.addPath(p); c.setStrokeColor(col); c.setLineWidth(width); c.setLineCap(.round); c.setLineJoin(.round); c.strokePath()
}
func gradient(_ c: CGContext, _ p: CGPath, _ colors: [CGColor], _ start: CGPoint, _ end: CGPoint) {
    c.saveGState(); c.addPath(p); c.clip()
    let g = CGGradient(colorsSpace: space, colors: colors as CFArray, locations: nil)!
    c.drawLinearGradient(g, start: start, end: end, options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
    c.restoreGState()
}
func ellipse(_ x: CGFloat,_ y: CGFloat,_ w: CGFloat,_ h: CGFloat) -> CGPath { CGPath(ellipseIn: rect(x,y,w,h), transform:nil) }
func rounded(_ x: CGFloat,_ y: CGFloat,_ w: CGFloat,_ h: CGFloat,_ r: CGFloat) -> CGPath {
    CGPath(roundedRect:rect(x,y,w,h),cornerWidth:r,cornerHeight:r,transform:nil)
}
// Shadow offset and blur ignore the context transform, so scale and flip them here.
func shadow(_ c: CGContext,_ p:CGPath,_ col:CGColor,_ blur:CGFloat,_ offset:CGFloat) {
    let k = CGFloat(c.width)/1024
    c.saveGState(); c.setShadow(offset: CGSize(width:0,height:-offset*k), blur: blur*k, color: col); fill(c,p,col); c.restoreGState()
}

func render(_ size: Int, to url: URL) {
    let c = CGContext(data:nil,width:size,height:size,bitsPerComponent:8,bytesPerRow:0,space:space,bitmapInfo:CGImageAlphaInfo.premultipliedLast.rawValue)!
    c.translateBy(x:0,y:CGFloat(size)); c.scaleBy(x:CGFloat(size)/1024,y:-CGFloat(size)/1024)
    c.setAllowsAntialiasing(true); c.setShouldAntialias(true)

    // The tile uses the same inset and generous corner rounding as modern macOS icons.
    let tile = rounded(100,100,824,824,184)
    shadow(c,tile,color(0x231008,0.44),25,12)
    gradient(c,tile,[color(0x523026),color(0x2D1B19),color(0x17151A)],point(190,110),point(850,945))
    c.saveGState(); c.addPath(tile); c.clip()
    let glow = CGGradient(colorsSpace:space,colors:[color(0xEA742B,0.55),color(0xB14F27,0.18),color(0x8A3D21,0)] as CFArray,locations:[0,0.55,1])!
    c.drawRadialGradient(glow,startCenter:point(420,326),startRadius:0,endCenter:point(420,326),endRadius:585,options:[])
    c.restoreGState()
    stroke(c,rounded(102,102,820,820,182),color(0xFFE6C7,0.14),4)
    
    // A folded laptop, seen from a shallow angle, doubles as the saucer.
    let laptopTop = shape { p in
        p.move(to:point(289,698)); p.addLine(to:point(706,698))
        p.addQuadCurve(to:point(728,708),control:point(720,698))
        p.addLine(to:point(791,746))
        p.addQuadCurve(to:point(779,759),control:point(807,757))
        p.addLine(to:point(245,759))
        p.addQuadCurve(to:point(233,746),control:point(217,757))
        p.addLine(to:point(269,708))
        p.addQuadCurve(to:point(289,698),control:point(280,698)); p.closeSubpath()
    }
    let laptopFront = shape { p in
        p.move(to:point(228,754)); p.addLine(to:point(796,754)); p.addLine(to:point(796,765))
        p.addQuadCurve(to:point(769,779),control:point(789,779)); p.addLine(to:point(255,779))
        p.addQuadCurve(to:point(228,765),control:point(235,779)); p.closeSubpath()
    }
    shadow(c,ellipse(214,739,594,65),color(0x100909,0.55),22,13)
    gradient(c,laptopFront,[color(0xAD8D77),color(0x5B504C),color(0x2A2426)],point(512,755),point(512,787))
    gradient(c,laptopTop,[color(0xF0D4B6),color(0xAA9086),color(0x6C6464)],point(487,689),point(532,765))
    stroke(c,shape{p in p.move(to:point(242,756)); p.addLine(to:point(782,756))},color(0xFFE4C7,0.8),4)
    fill(c,rounded(464,758,96,8,4),color(0x33292A))
    fill(c,rounded(748,764,21,4,2),color(0xFFAA53))

    // Cup cast shadow and rounded handle.
    fill(c,ellipse(304,697,369,38),color(0x4B271E,0.38))
    let handle = shape { p in
        p.move(to:point(648,496)); p.addCurve(to:point(731,494),control1:point(674,482),control2:point(712,480))
        p.addCurve(to:point(748,565),control1:point(759,506),control2:point(766,541))
        p.addCurve(to:point(648,620),control1:point(729,598),control2:point(686,620))
    }
    stroke(c,handle,color(0x48251B,0.7),61)
    stroke(c,handle,color(0xE8AE79),48)
    stroke(c,shape{p in p.move(to:point(660,491)); p.addCurve(to:point(737,511),control1:point(698,477),control2:point(724,488))},color(0xFFF0CE,0.83),10)

    let cup = shape { p in
        p.move(to:point(299,446)); p.addLine(to:point(661,446))
        p.addCurve(to:point(641,623),control1:point(664,505),control2:point(655,573))
        p.addCurve(to:point(562,703),control1:point(627,675),control2:point(605,698))
        p.addQuadCurve(to:point(397,703),control:point(480,715))
        p.addCurve(to:point(319,623),control1:point(350,698),control2:point(333,675))
        p.addCurve(to:point(299,446),control1:point(306,573),control2:point(296,505)); p.closeSubpath()
    }
    shadow(c,cup,color(0x1F110B,0.41),20,11)
    gradient(c,cup,[color(0xFFF0D5),color(0xF0CC9C),color(0xCB8F61)],point(323,475),point(675,690))
    stroke(c,shape{p in p.move(to:point(313,490)); p.addCurve(to:point(355,650),control1:point(315,553),control2:point(328,613))},color(0xFFFAED,0.47),11)
    
    // Warm porcelain rim and dark espresso with a subtle crema ring.
    gradient(c,ellipse(298,400,365,110),[color(0xFFDFC0),color(0xFFF8E4),color(0xD89B70)],point(480,400),point(480,514))
    gradient(c,ellipse(322,421,317,69),[color(0x5C291A),color(0x9E4F23),color(0x371B15)],point(480,422),point(480,492))
    stroke(c,shape{p in p.move(to:point(340,454)); p.addCurve(to:point(620,454),control1:point(404,493),control2:point(551,493))},color(0xD18A4D,0.8),5)
    
    // Lightning is the visual shorthand for keeping the computer awake.
    let bolt = shape { p in
        p.move(to:point(502,528)); p.addLine(to:point(425,611)); p.addLine(to:point(474,611))
        p.addLine(to:point(457,669)); p.addLine(to:point(536,580)); p.addLine(to:point(488,580)); p.closeSubpath()
    }
    gradient(c,bolt,[color(0xD86529),color(0xA43E20)],point(460,528),point(500,670))

    // Two bold plumes, deliberately simple so the mark survives at small sizes.
    let steam1 = shape { p in
        p.move(to:point(444,370)); p.addCurve(to:point(429,310),control1:point(411,349),control2:point(409,326))
        p.addCurve(to:point(446,227),control1:point(455,284),control2:point(469,261))
    }
    let steam2 = shape { p in
        p.move(to:point(535,368)); p.addCurve(to:point(527,316),control1:point(509,350),control2:point(510,333))
        p.addCurve(to:point(548,260),control1:point(543,300),control2:point(555,279))
    }
    c.saveGState()
    c.setShadow(offset:CGSize(width:0,height:0),blur:19*CGFloat(size)/1024,color:color(0xFF8733,0.5))
    stroke(c,steam1,color(0xFFD5A0),30); stroke(c,steam2,color(0xFFAE68),25)
    c.restoreGState()

    let image = c.makeImage()!
    let d = CGImageDestinationCreateWithURL(url as CFURL, UTType.png.identifier as CFString, 1, nil)!
    CGImageDestinationAddImage(d,image,nil)
    precondition(CGImageDestinationFinalize(d))
}
let dir = URL(fileURLWithPath:CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : ".",isDirectory:true)
let iconset = dir.appendingPathComponent("MacCofe.iconset",isDirectory:true)
try FileManager.default.createDirectory(at:iconset,withIntermediateDirectories:true)
for s in [16,32,128,256,512] {
    render(s,to:iconset.appendingPathComponent("icon_\(s)x\(s).png"))
    render(s*2,to:iconset.appendingPathComponent("icon_\(s)x\(s)@2x.png"))
}
render(1024,to:dir.appendingPathComponent("MacCofe.png"))
