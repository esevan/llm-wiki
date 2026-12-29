// Synthetic evaluation documents only. PNG byte hashes are pinned in the corpus.
// Run on macOS with: swift render.swift <output-directory>
import AppKit
import Foundation
let output = CommandLine.arguments[1]
let docs: [(String,String,String,[(String,String)])] = [
 ("capture-calendar.png","Library • Room A","Calendar invite  |  Mon Oct 5, 2026 8:10 AM",[
 ("Orientation for volunteers","Wed Oct 14 • 9:00 AM – 11:00 AM"),("Guest count","24 volunteers"),("Furniture","Three 8-seat tables requested"),("Status","Tentative • room confirmation pending")]),
 ("capture-room-email.png","Re: Oct 14 orientation","From: Dana, room manager  |  Wed Oct 7, 2026 3:42 PM",[
 ("Hi Alex,","We can accommodate 18 volunteers in Room A."),("Time","Please change the start to 9:45 AM."),("Layout","Two 6-seat tables plus one 6-seat bench."),("Access","Two volunteers need step-free access; one of those also needs a hearing loop."),("Reply by","Friday Oct 9, 4:00 PM • route details still pending."),("Reservation","This email confirms availability only; no reservation has been made.")]),
 ("venue-quote.png","Parkside Community Center","Quote Q-284  |  Oct 12, 2026  |  Valid through Oct 16",[
 ("Room C · 10:00–12:00","Unavailable — existing booking"),("Room C · 13:00–15:00","Available · hold not placed"),("Facility / cleaning","$110.00 / $20.00"),("Refundable key deposit","$50.00 (due only on booking)"),("Subtotal before tax","$130.00, excludes refundable deposit"),("Access","Step-free entrance confirmed; hearing loop pending"),("Status","Quote only • not booked • no payment received")]),
 ("print-quote.png","Cedar Print Studio","Estimate P-812  |  Oct 8, 2026",[
 ("Brochure printing","120 copies · $3.00 each = $360.00"),("Delivery","$18.00"),("Discount","5% proposed on printing only; not approved"),("Total before tax","$378.00 before any discount"),("Status","Estimate only · not ordered · no deposit")])
]
let bg = NSColor(srgbRed:0.94,green:0.96,blue:0.98,alpha:1)
let ink = NSColor(srgbRed:0.08,green:0.13,blue:0.21,alpha:1)
let muted = NSColor(srgbRed:0.28,green:0.36,blue:0.45,alpha:1)
func draw(_ text:String, _ point:NSPoint, _ size:CGFloat, _ weight:NSFont.Weight, _ color:NSColor) {
 (text as NSString).draw(at:point,withAttributes:[.font:NSFont.systemFont(ofSize:size,weight:weight),.foregroundColor:color])
}
for (name,title,subtitle,rows) in docs {
 let width=1200,height=CGFloat(185+rows.count*83)
 let bitmap=NSBitmapImageRep(bitmapDataPlanes:nil,pixelsWide:width,pixelsHigh:Int(height),bitsPerSample:8,samplesPerPixel:4,hasAlpha:true,isPlanar:false,colorSpaceName:.deviceRGB,bytesPerRow:0,bitsPerPixel:0)!
 NSGraphicsContext.saveGraphicsState();NSGraphicsContext.current=NSGraphicsContext(bitmapImageRep:bitmap)
 bg.setFill();NSBezierPath(rect:NSRect(x:0,y:0,width:CGFloat(width),height:height)).fill()
 NSColor.white.setFill();NSBezierPath(roundedRect:NSRect(x:28,y:26,width:CGFloat(width)-56,height:height-52),xRadius:16,yRadius:16).fill()
 draw(title,NSPoint(x:60,y:height-91),38,.semibold,ink)
 draw(subtitle,NSPoint(x:61,y:height-127),24,.regular,muted)
 for (i,row) in rows.enumerated() {
   let y=height-190-CGFloat(i*83)
   draw(row.0,NSPoint(x:61,y:y+25),21,.medium,muted)
   draw(row.1,NSPoint(x:61,y:y-7),29,.regular,ink)
   bg.setFill();NSBezierPath(rect:NSRect(x:61,y:y-21,width:CGFloat(width)-122,height:1)).fill()
 }
 NSGraphicsContext.restoreGraphicsState()
 try bitmap.representation(using:.png,properties:[:])!.write(to:URL(fileURLWithPath:output).appendingPathComponent(name))
}
